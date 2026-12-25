// Drives the browser build of the whole application — the real bundle, from its own default
// project — through the rows of the web gate, in one headless browser, and judges each row. A row
// passes only when everything it names held, and every check of where the page's focus is reads
// the element that has it: it must be named, and described by what the row expects. In Chromium
// that is the browser's real accessibility tree, read over the DevTools protocol and asserted —
// role, name, description; Firefox has no such protocol, so there the check is Playwright's own
// computation of the role and name with the description read from aria-describedby, and every
// Firefox row says so: its real tree is the sitting's.
//
//   PLAYWRIGHT_FROM=…/insiculous_web/package.json \
//   node web-app-probe.mjs --url http://127.0.0.1:PORT/bundle/index.html \
//       --gate-url http://127.0.0.1:PORT/gate/index.html --browser chromium \
//       [--group matrix] [--rows nine-steps,held-key] [--shows-desktop] [--marker TEXT]
//       [--site-url http://127.0.0.1:PORT/midi-evil/play/] [--worker-marker TEXT] [--site-control NAME]
//       [--synth-sounds N] [--without-heavy] [--stop-once-said TEXT]...
//
// --without-heavy leaves out of a group the rows marked `heavy`, which render at the browser's
// limits for as long as the rest of their group together, and names each. --stop-once-said, given
// once for each reason a negative control must show, ends a row as failed once its failures have
// said them all: what the row would go on to do under a broken application shows nothing more.
//
// The rows are in web-app-rows.mjs, the matrix's in web-app-matrix-rows.mjs, the automation
// lanes' in web-app-lane-rows.mjs, the Mixer's in web-app-mixer-rows.mjs, the Keyboard's in
// web-app-keyboard-rows.mjs, the Pads' in web-app-pads-rows.mjs, the Synth's in web-app-synth-rows.mjs, the sound's in web-app-playing-rows.mjs, the MIDI input's in web-app-midi-rows.mjs and Recover rhythm from
// WAV's in web-app-recover-rows.mjs, every one with the
// audio tap of web-app-audio-tap.mjs installed before the page's own scripts, so whatever a row
// plays is heard by the gate and by nobody else; a row of the midi group has the stand-in of
// web-app-midi-stand-in.mjs installed too, in place of the browser's own MIDI, unless it is the
// row through the machine's real MIDI Through port. --midi-sends-nothing makes the stand-in's
// inputs send nothing, the take row's negative control. Each runs in a
// fresh page, on the bundle it names: the visitor's (--url) or the gate's (--gate-url), which
// opens the row's fixture by `?fixture=`. --shows-desktop adds `?shows=desktop` to every page
// of the gate's bundle, as the absence walk's negative control asks; --marker is the text only
// the gate's bundle compiles in, and --worker-marker the text only the gate's worker does;
// --synth-sounds is the library's count of factory synth sounds, which rows that say a sound's
// place read; without it the probe reads the count from the list itself with
// synth-sound-count.sh, as the gate does, so a row run directly says the same. The
// site's rows, in web-app-site-rows.mjs, run on the site's own page (--site-url), the visitor's
// bundle as the site serves it; --site-control names one of that file's negative controls, which
// changes the site's page alone. Keys are Playwright's, delivered to
// the page past the browser's own shortcut handling, so what a browser itself does with a chord —
// open a dialog, go back, print — is never shown here: the rows that hand a chord to the browser
// show that the application never received it, did nothing and wrote nothing, and that the
// chord was not cancelled, and they say the rest is the sitting's.
//
// Exit status: 0, every row held; 1, a row failed, each failure on a line beginning "FAILED:";
// 2, the tooling failed — Playwright would not load, the browser would not launch, the tap could
// not hear what it must, or the browser has nowhere to play to, which refuses the playing group
// rather than failing it — and nothing was judged; a row that outlives its deadline fails, so a
// hang never stands in for a result.

import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

import { installAudioTap } from "./web-app-audio-tap.mjs";
import { KEYBOARD_ROWS } from "./web-app-keyboard-rows.mjs";
import { PADS_ROWS } from "./web-app-pads-rows.mjs";
import { SYNTH_ROWS } from "./web-app-synth-rows.mjs";
import { LANE_ROWS } from "./web-app-lane-rows.mjs";
import { MATRIX_ROWS } from "./web-app-matrix-rows.mjs";
import { MIXER_ROWS } from "./web-app-mixer-rows.mjs";
import { MIDI_ROWS, midiThroughIsClear } from "./web-app-midi-rows.mjs";
import { installMidiStandIn } from "./web-app-midi-stand-in.mjs";
import { PAGE_ROWS } from "./web-app-page-rows.mjs";
import { PLAYING_ROWS, preflightTheTap } from "./web-app-playing-rows.mjs";
import { RECOVER_ROWS } from "./web-app-recover-rows.mjs";
import { SITE_CONTROLS, SITE_ROWS } from "./web-app-site-rows.mjs";
import { SOUNDS_ROWS } from "./web-app-sounds-rows.mjs";
import { FILES_ROWS } from "./web-app-files-rows.mjs";
import { MADE_FILES_ROWS } from "./web-app-made-files-rows.mjs";
import { ROWS as EARLIER_ROWS, plain } from "./web-app-rows.mjs";
import { WORKER_ROWS } from "./web-app-worker-rows.mjs";
import { ZIP_ROWS } from "./web-app-zip-rows.mjs";

// Every row, each in the group it runs in. The groups run apart, each under its own deadline.
const ROWS = Object.fromEntries(
  [
    ...Object.entries(PAGE_ROWS),
    ...Object.entries(EARLIER_ROWS).map(([name, row]) => [name, { group: "keys-and-bridge", ...row }]),
    ...Object.entries(MATRIX_ROWS).map(([name, row]) => [name, { group: "matrix", bundle: "gate", ...row }]),
    ...Object.entries(LANE_ROWS).map(([name, row]) => [name, { group: "lanes", bundle: "gate", ...row }]),
    ...Object.entries(MIXER_ROWS).map(([name, row]) => [name, { group: "mixer", bundle: "gate", ...row }]),
    ...Object.entries(KEYBOARD_ROWS).map(([name, row]) => [name, { group: "keyboard", bundle: "gate", ...row }]),
    ...Object.entries(PADS_ROWS).map(([name, row]) => [name, { group: "pads", bundle: "gate", ...row }]),
    ...Object.entries(SYNTH_ROWS).map(([name, row]) => [name, { group: "synth", bundle: "gate", ...row }]),
    ...Object.entries(PLAYING_ROWS).map(([name, row]) => [name, { group: "playing", bundle: "gate", ...row }]),
    ...Object.entries(MIDI_ROWS).map(([name, row]) => [name, { group: "midi", bundle: "gate", ...row }]),
    ...Object.entries(WORKER_ROWS).map(([name, row]) => [name, { group: "worker", bundle: "gate", ...row }]),
    ...Object.entries(FILES_ROWS).map(([name, row]) => [name, { group: "files", bundle: "gate", ...row }]),
    ...Object.entries(MADE_FILES_ROWS).map(([name, row]) => [name, { group: "files", bundle: "gate", ...row }]),
    ...Object.entries(RECOVER_ROWS).map(([name, row]) => [name, { group: "recover", bundle: "gate", ...row }]),
    ...Object.entries(ZIP_ROWS).map(([name, row]) => [name, { group: "zip", bundle: "gate", ...row }]),
    ...Object.entries(SOUNDS_ROWS).map(([name, row]) => [name, { group: "sounds", bundle: "gate", ...row }]),
    ...Object.entries(SITE_ROWS).map(([name, row]) => [name, { group: "site", bundle: "site", ...row }]),
  ],
);

// A browser's tree collapses runs of white space in a description; so does every comparison.
function collapsed(text) {
  return plain(text).replace(/\s+/g, " ");
}

const LOAD_DEADLINE_MILLISECONDS = 60000;
const ROW_DEADLINE_MILLISECONDS = 120000;
const EVERY_REASON_SAID = Symbol("every reason said");
const VIEWPORT = { width: 1440, height: 900 };

class ToolingFailure extends Error {}

// The library's count of factory synth sounds, read from the list by the script the gate uses.
function synthSoundsFromTheList() {
  const script = join(dirname(fileURLToPath(import.meta.url)), "synth-sound-count.sh");
  try {
    return Number(execFileSync(script, { encoding: "utf8" }).trim());
  } catch (error) {
    throw new ToolingFailure(`the count of synth sounds could not be read: ${error.message}`);
  }
}

function parseArguments(argv) {
  const settings = { url: null, gateUrl: null, siteUrl: null, browser: null, rows: null, group: null, showsDesktop: false, midiSendsNothing: false, howThePageSaves: false, marker: null, workerMarker: null, groupSeconds: null, gateQuery: null, siteControl: null, synthSounds: null, savesBy: null, withoutHeavy: false, stopOnceSaid: [] };
  const switches = { "--shows-desktop": "showsDesktop", "--midi-sends-nothing": "midiSendsNothing", "--how-the-page-saves": "howThePageSaves", "--without-heavy": "withoutHeavy" };
  for (let index = 0; index < argv.length; index += 2) {
    const flag = argv[index];
    if (switches[flag]) {
      settings[switches[flag]] = true;
      index -= 1;
      continue;
    }
    const value = argv[index + 1];
    if (value === undefined) throw new ToolingFailure(`${flag} needs a value`);
    if (flag === "--url") settings.url = value;
    else if (flag === "--gate-url") settings.gateUrl = value;
    else if (flag === "--browser") settings.browser = value;
    else if (flag === "--rows") settings.rows = value.split(",");
    else if (flag === "--group") settings.group = value;
    else if (flag === "--marker") settings.marker = value;
    else if (flag === "--group-seconds") settings.groupSeconds = Number(value);
    else if (flag === "--gate-query") settings.gateQuery = value;
    else if (flag === "--site-url") settings.siteUrl = value;
    else if (flag === "--worker-marker") settings.workerMarker = value;
    else if (flag === "--site-control") settings.siteControl = value;
    else if (flag === "--synth-sounds") settings.synthSounds = Number(value);
    else if (flag === "--stop-once-said") settings.stopOnceSaid.push(value);
    else throw new ToolingFailure(`unknown argument ${flag}`);
  }
  if (!settings.url || !["chromium", "firefox"].includes(settings.browser)) {
    throw new ToolingFailure("usage: --url URL [--gate-url URL] --browser chromium|firefox [--group G] [--rows A,B] [--shows-desktop] [--midi-sends-nothing] [--how-the-page-saves] [--marker TEXT] [--worker-marker TEXT] [--site-url URL] [--site-control NAME] [--synth-sounds N, read from the list when not given] [--without-heavy] [--stop-once-said TEXT]...");
  }
  if (settings.synthSounds === null) settings.synthSounds = synthSoundsFromTheList();
  for (const row of settings.rows ?? []) {
    if (!ROWS[row]) throw new ToolingFailure(`no row named ${row}`);
  }
  if (settings.synthSounds !== null && !(settings.synthSounds > 0)) {
    throw new ToolingFailure("--synth-sounds needs the library's count of synth sounds");
  }
  if (settings.siteControl && !SITE_CONTROLS[settings.siteControl]) {
    throw new ToolingFailure(`no site control named ${settings.siteControl}`);
  }
  if (settings.group && !Object.values(ROWS).some((row) => row.group === settings.group)) {
    throw new ToolingFailure(`no group named ${settings.group}`);
  }
  // A row that may take most of its group's time would leave the group's own deadline nothing to
  // stand for. Only the rows this run will run are held to the deadline it runs under.
  for (const name of settings.howThePageSaves ? [] : selectedRows(settings)) {
    const seconds = ROWS[name].deadlineSeconds ?? ROW_DEADLINE_MILLISECONDS / 1000;
    if (settings.groupSeconds && seconds > settings.groupSeconds / 2) {
      throw new ToolingFailure(`the row ${name} may take ${seconds} s, more than half its group's ${settings.groupSeconds} s`);
    }
  }
  return settings;
}

// The rows named, or else every row of the group named, or else every row; the heavy ones left out
// of the last two when the run is without them.
function selectedRows(settings) {
  return settings.rows ?? rowsOfTheGroup(settings).filter((name) => !settings.withoutHeavy || !ROWS[name].heavy);
}

function rowsOfTheGroup(settings) {
  return Object.keys(ROWS).filter((name) => !settings.group || ROWS[name].group === settings.group);
}

// The page a row starts on: its bundle's, with its fixture and the gate's settings it asks for,
// and, for a negative control, the desktop's set of controls or the control's own setting. A
// row's query may differ by how the page saves, given as a function of it.
export function rowUrl(settings, row, query = row.query) {
  if (typeof query === "function") query = query({ savesBy: settings.savesBy });
  if (row.bundle === "site") {
    if (!settings.siteUrl) throw new ToolingFailure("a row on the site's page needs --site-url");
    return settings.siteUrl;
  }
  if (row.bundle !== "gate" && !settings.showsDesktop) return settings.url;
  if (!settings.gateUrl) throw new ToolingFailure("a row on the gate's bundle needs --gate-url");
  const parts = [
    row.fixture ? `fixture=${row.fixture}` : null,
    query ?? null,
    settings.showsDesktop ? "shows=desktop" : null,
    settings.gateQuery,
  ].filter(Boolean);
  return `${settings.gateUrl}${parts.length ? `?${parts.join("&")}` : ""}`;
}

function loadPlaywright() {
  const packageJson = process.env.PLAYWRIGHT_FROM;
  if (!packageJson) throw new ToolingFailure("PLAYWRIGHT_FROM names no package.json to load Playwright beside");
  try {
    return createRequire(packageJson)("playwright");
  } catch (error) {
    throw new ToolingFailure(`Playwright could not be loaded beside ${packageJson}: ${error.message}`);
  }
}

// Installed before the page's own scripts: every write the live region receives, as mutation
// records, so a write replaced within one task is still counted; and, for every keydown, whether
// it reached the canvas or the text entry — eframe's listeners are there — and whether its default
// was cancelled once the whole dispatch had run.
function instrumentPage() {
  window.midiEvilGate = {
    writes: [],
    keys: [],
    // Every offset that can move the page, both ways. The body is one beside the document: it
    // hides its overflow under a root that hides its own, so it is a scroll container, and
    // focusing a control below the window scrolls the body and not the document.
    pageScroll: () => [
      window.scrollX,
      window.scrollY,
      document.scrollingElement.scrollLeft,
      document.scrollingElement.scrollTop,
      document.body.scrollLeft,
      document.body.scrollTop,
    ],
  };
  const gate = window.midiEvilGate;
  window.addEventListener(
    "keydown",
    (event) => {
      const record = { key: event.key, reached: false, cancelled: false };
      gate.keys.push(record);
      // Watched from the first key on; a listener added before the event reaches its target
      // still hears it.
      for (const id of ["midi-evil-canvas", "midi-evil-text-entry"]) {
        const element = document.getElementById(id);
        if (element && !element.midiEvilGateWatched) {
          element.midiEvilGateWatched = true;
          element.addEventListener("keydown", (seen) => {
            const pending = gate.keys.findLast((key) => key.key === seen.key);
            if (pending) pending.reached = true;
          });
        }
      }
      setTimeout(() => {
        record.cancelled = event.defaultPrevented;
      }, 0);
    },
    true,
  );
  document.addEventListener("DOMContentLoaded", () => {
    const live = document.getElementById("midi-evil-live");
    new MutationObserver((records) => {
      for (let index = 0; index < records.length; index += 1) gate.writes.push(live.textContent);
    }).observe(live, { childList: true, characterData: true, subtree: true });
  });
}

// What the gate reads of the page, one call: where the page's focus is, the current element, the
// live region's writes since the last read, the canvas's data attributes and the scroll position.
function readPage() {
  const gate = window.midiEvilGate;
  const active = document.activeElement;
  const current = document.getElementById("midi-evil-current");
  const live = document.getElementById("midi-evil-live");
  const canvas = document.getElementById("midi-evil-canvas");
  return {
    activeId: active?.id ?? "",
    activeTag: active?.tagName.toLowerCase() ?? "",
    current: current.textContent,
    currentHasElements: current.children.length > 0,
    liveHasElements: live.children.length > 0,
    writes: gate.writes.splice(0),
    keys: gate.keys.splice(0),
    edge: canvas.dataset.focusEdge ?? "",
    unsaved: canvas.dataset.unsaved === "true",
    scroll: gate.pageScroll(),
  };
}

class Probe {
  constructor(browser, browserName, userAgent, log) {
    this.browser = browser;
    this.browserName = browserName;
    this.userAgent = userAgent;
    this.log = log;
    this.failures = [];
    this.errors = [];
  }

  // A fresh page in a context of its own: a page left with unsaved work asks before it is left,
  // and that prompt is never part of a row. (Playwright's handling of it differs: with no dialog
  // listener, Chromium's prompt is accepted for the script; headless Firefox raises none for a
  // navigation no person started.) `before` runs on the new page before it loads, and with
  // `waitForEditor` false the row reads the page before the application has started. An
  // `untouched` page is read through its console alone, from the moment it opens: the tap and the
  // bridge report there, and nothing the probe does to read it counts as a gesture.
  // `touch` gives the page a touch screen beside its mouse and keys, for a row that taps.
  async open(url, { viewport = VIEWPORT, before = null, waitForEditor = true, untouched = false, touch = false } = {}) {
    this.url = url;
    let context;
    if (this.persistentContext) {
      // The one context of a persistent profile outlives its pages, as its private file system
      // must; closing a page runs no leave-page handler either.
      for (const page of this.persistentContext.pages()) await page.close();
      context = this.persistentContext;
    } else {
      // Closing a context runs no leave-page handler.
      if (this.page) await this.page.context().close();
      context = await this.browser.newContext({
        viewport,
        hasTouch: touch,
        ...(this.userAgent ? { userAgent: this.userAgent } : {}),
      });
    }
    if (this.permissions && this.browserName === "chromium") {
      await context.grantPermissions(this.permissions, { origin: new URL(url).origin });
    }
    this.page = await context.newPage();
    // Playwright takes a file chooser only while something listens for one, and turns that on
    // and off as listeners come and go: a chooser opened in between is the browser's own,
    // which a headless browser cancels at once. One listener for the page's life keeps it on.
    this.takesChoosers = () => {};
    this.page.on("filechooser", this.takesChoosers);
    await this.page.addInitScript(installAudioTap, { reportThroughConsole: untouched });
    if (this.midiStandIn) await this.page.addInitScript(installMidiStandIn, this.midiStandIn);
    await this.page.addInitScript(instrumentPage);
    this.console = [];
    this.untouchedCurrent = "";
    this.page.on("pageerror", (error) => this.errors.push(`the page raised: ${error.message}`));
    this.page.on("console", (message) => {
      if (message.type() === "error") this.errors.push(`the console logged an error: ${message.text().slice(0, 300)}`);
      const line = { at: Date.now(), type: message.type(), text: message.text() };
      this.console.push(line);
      if (line.text.startsWith("midi-evil-current: ")) this.untouchedCurrent = plain(line.text.slice(19));
    });
    this.cdp = null;
    if (before) await before(this.page);
    const response = await this.page.goto(url, { waitUntil: "load", timeout: LOAD_DEADLINE_MILLISECONDS });
    // Without the shell there is nothing to wait for, and every read after this would fail on it.
    const lacking = await this.page.evaluate(() =>
      document.getElementById("midi-evil-current") ? null : { address: location.href, state: document.readyState, html: document.documentElement.outerHTML.slice(0, 300) },
    );
    if (lacking) throw new Error(`the page opened without the shell: status ${response?.status()}, ${JSON.stringify(lacking)}`);
    if (untouched) {
      const started = await this.waitForConsole(() => this.untouchedCurrent && this.untouchedCurrent !== "Loading the editor", LOAD_DEADLINE_MILLISECONDS);
      if (!started) throw new Error("the editor never said it had started, through the console");
      return;
    }
    if (!waitForEditor) return;
    await this.page.waitForFunction(
      () => document.getElementById("midi-evil-current")?.textContent !== "Loading the editor"
        || document.getElementById("midi-evil-canvas")?.dataset.gateRefused,
      null,
      { timeout: LOAD_DEADLINE_MILLISECONDS },
    );
    const refused = await this.page.evaluate(() => document.getElementById("midi-evil-canvas")?.dataset.gateRefused ?? "");
    if (refused) throw new Error(`the gate's bundle refused the query: ${refused}`);
    if (this.browserName === "chromium") {
      this.cdp = await this.page.context().newCDPSession(this.page);
      await this.cdp.send("Accessibility.enable");
    }
    await this.settle();
    await this.read();
  }

  // Waits, reading nothing of the page but its console, until `predicate` holds; false if it never
  // did within `milliseconds`.
  async waitForConsole(predicate, milliseconds = 10000) {
    const until = Date.now() + milliseconds;
    while (Date.now() < until) {
      if (predicate()) return true;
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    return predicate();
  }

  // A key on an untouched page, then a wait, read through the console alone.
  async pressUntouched(chord, milliseconds = 150) {
    await this.page.keyboard.press(chord);
    await new Promise((resolve) => setTimeout(resolve, milliseconds));
    this.log(`after ${chord}, read through the console: current: ${this.untouchedCurrent.slice(0, 150)}`);
    return this.untouchedCurrent;
  }

  fail(message) {
    this.failures.push(message);
    this.log(`FAILED: ${message}`);
    const said = this.failures.map((failure) => `FAILED: ${failure}`).join("\n");
    const reasons = this.settings?.stopOnceSaid ?? [];
    if (reasons.length && reasons.every((reason) => said.includes(reason))) this.everyReasonSaid?.();
  }

  check(condition, message) {
    if (!condition) this.fail(message);
    return condition;
  }

  // Lets the frames a key asks for run: eframe answers on the next animation frame, and a name the
  // announcer holds back asks for one more.
  async settle(extraMilliseconds = 80) {
    await this.page.evaluate(
      (wait) =>
        new Promise((resolve) => {
          let frames = 0;
          const next = () => (++frames >= 4 ? setTimeout(resolve, wait) : requestAnimationFrame(next));
          requestAnimationFrame(next);
        }),
      extraMilliseconds,
    );
  }

  async read() {
    const state = await this.page.evaluate(readPage);
    this.last = state;
    return state;
  }

  describe(label, state) {
    const writes = state.writes.map((write) => JSON.stringify(write)).join(", ");
    this.log(
      `after ${label}: focus ${state.activeTag}#${state.activeId}, edge ${state.edge}` +
        `${state.unsaved ? ", unsaved" : ""}\n    current: ${state.current.slice(0, 150)}` +
        `\n    writes: ${writes || "none"}`,
    );
  }

  // `extraMilliseconds` past the frames a key asks for; a walk over every stop waits less.
  async press(chord, label = chord, extraMilliseconds = 80) {
    await this.page.keyboard.press(chord);
    await this.settle(extraMilliseconds);
    const state = await this.read();
    this.describe(label, state);
    return state;
  }

  async type(text) {
    await this.page.keyboard.type(text);
    await this.settle();
    const state = await this.read();
    this.describe(`typing ${JSON.stringify(text)}`, state);
    return state;
  }

  // Presses `chord` until the current element begins with `text`. A Tab that leaves the editor
  // comes round again into it, as the next Tab would in a browser with a window around the page
  // (headless Firefox has none, and leaves the focus where it went): by the sentinel on the side
  // it would enter from, whatever stands between it and the top or the end of the page.
  async pressUntil(chord, text, most = 90) {
    for (let count = 0; count < most; count += 1) {
      let state = await this.press(chord);
      if (plain(state.current).startsWith(text)) return state;
      const left = state.activeId !== "midi-evil-canvas" && state.activeId !== "midi-evil-text-entry";
      if (left && (chord === "Tab" || chord === "Shift+Tab")) {
        const sentinel = chord === "Tab" ? "midi-evil-enter-first" : "midi-evil-enter-last";
        await this.page.evaluate((id) => document.getElementById(id).focus(), sentinel);
        await this.settle();
        state = await this.read();
        this.describe(`${chord}, coming round into the editor`, state);
        if (plain(state.current).startsWith(text)) return state;
      }
    }
    this.fail(`${chord} never reached a control beginning ${JSON.stringify(text)}`);
    return this.last;
  }

  // The element with the page's focus, as the browser's real tree has it (Chromium) or as
  // Playwright computes it (Firefox).
  async focusedNode() {
    if (this.cdp) {
      const { result } = await this.cdp.send("Runtime.evaluate", { expression: "document.activeElement" });
      const { nodes } = await this.cdp.send("Accessibility.getPartialAXTree", {
        objectId: result.objectId,
        fetchRelatives: false,
      });
      const node = nodes.find((candidate) => !candidate.ignored) ?? nodes[0];
      return {
        judge: "Chromium's tree over CDP",
        role: node?.role?.value ?? "",
        name: node?.name?.value ?? "",
        description: node?.description?.value ?? "",
      };
    }
    const snapshot = await this.page.locator(":focus").ariaSnapshot({ timeout: 5000 }).catch(() => "");
    const match = /^- (\w+)(?: "((?:[^"\\]|\\.)*)")?/.exec(snapshot.trim());
    const description = await this.page.evaluate(() => {
      const ids = document.activeElement?.getAttribute("aria-describedby") ?? "";
      return ids
        .split(/\s+/)
        .map((id) => document.getElementById(id)?.textContent ?? "")
        .join(" ")
        .trim();
    });
    return {
      judge: "Playwright's computation",
      role: match?.[1] ?? "",
      name: (match?.[2] ?? "").replaceAll('\\"', '"'),
      description,
    };
  }

  // The element with the page's focus is the canvas, or, with `entry` named, the adopted text
  // entry carrying that name; it is named, and its description holds `described`.
  async expectFocus(described, entry = null) {
    const node = await this.focusedNode();
    const wantedRole = entry ? "textbox" : "application";
    const wantedName = entry ?? "MIDI Evil editor";
    const ok =
      this.check(node.role === wantedRole, `the focused element's role is ${JSON.stringify(node.role)}, not ${wantedRole} (${node.judge})`) &
      this.check(node.name === wantedName, `the focused element is named ${JSON.stringify(node.name)}, not ${JSON.stringify(wantedName)} (${node.judge})`) &
      this.check(
        collapsed(node.description).includes(collapsed(described)),
        `the focused element's description ${JSON.stringify(node.description.slice(0, 120))} does not hold ${JSON.stringify(described)} (${node.judge})`,
      );
    this.log(`    focused: ${node.role} ${JSON.stringify(node.name)} — judged by ${node.judge}`);
    return Boolean(ok);
  }

  expectWrites(state, wanted, label) {
    const writes = state.writes.map(plain);
    if (!this.check(writes.length === wanted.length, `${label}: ${writes.length} writes, not ${wanted.length}: ${JSON.stringify(writes)}`)) return;
    wanted.forEach((text, index) =>
      this.check(writes[index].includes(text), `${label}: write ${JSON.stringify(writes[index])} does not hold ${JSON.stringify(text)}`),
    );
  }

  async pageAnswersUnsaved(firstScript = null) {
    return this.page.evaluate((script) => {
      if (script) new Function(script)();
      const event = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(event);
      return event.defaultPrevented;
    }, firstScript);
  }
}

// How the gate's bundle, with none of its stand-ins, says the page saves: by writing where the
// browser has a save picker, by downloading where it has none. The visitor's bundle finds it the
// same way.
async function howThePageSaves(engine, settings) {
  if (!settings.gateUrl) throw new ToolingFailure("how the page saves is asked of the gate's bundle, which needs --gate-url");
  const browser = await launch(engine, settings, {});
  try {
    const page = await (await browser.newContext({ viewport: VIEWPORT })).newPage();
    await page.goto(settings.gateUrl, { waitUntil: "load", timeout: LOAD_DEADLINE_MILLISECONDS });
    const handle = await page
      .waitForFunction(() => document.getElementById("midi-evil-canvas")?.dataset.savesBy, null, { timeout: LOAD_DEADLINE_MILLISECONDS })
      .catch(() => {
        throw new ToolingFailure("the gate's bundle never said how the page saves");
      });
    return await handle.jsonValue();
  } finally {
    await browser.close();
  }
}

// Where a row's downloads land: under the repository's target/, never the machine's temporary
// directory, since a download at the WAV's limit is hundreds of mebibytes.
const DOWNLOADS = new URL("../../../target/web-files/downloads/", import.meta.url).pathname;
// Where a row's persistent profile is kept while it runs, and removed after: on disk, as the
// browser's private file system must be for a row of gibibytes.
const PROFILES = new URL("../../../target/web-files/profiles/", import.meta.url).pathname;

function launchOptions(settings, firefoxUserPrefs) {
  return settings.browser === "firefox"
    ? { headless: true, downloadsPath: DOWNLOADS, firefoxUserPrefs: { "webgl.force-enabled": true, ...firefoxUserPrefs } }
    : { headless: true, downloadsPath: DOWNLOADS, args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] };
}

function launch(engine, settings, firefoxUserPrefs) {
  return engine.launch(launchOptions(settings, firefoxUserPrefs)).catch((error) => {
    throw new ToolingFailure(`${settings.browser} did not launch: ${error.message.split("\n")[0]}`);
  });
}

// Chromium's one persistent context, for a row whose files must be on disk: the gate's default
// context is off the record there and keeps its private file system in memory. Firefox's
// ordinary context keeps it in the profile, which the gate puts under target/.
async function launchPersistent(engine, settings, name, definition) {
  const profile = join(PROFILES, `${name}-${process.pid}`);
  rmSync(profile, { recursive: true, force: true });
  mkdirSync(profile, { recursive: true });
  const context = await engine
    .launchPersistentContext(profile, {
      ...launchOptions(settings, definition.firefoxUserPrefs),
      acceptDownloads: true,
      viewport: VIEWPORT,
      ...(definition.userAgent ? { userAgent: definition.userAgent } : {}),
    })
    .catch((error) => {
      throw new ToolingFailure(`${settings.browser} did not launch a persistent context: ${error.message.split("\n")[0]}`);
    });
  return {
    context,
    async close() {
      await context.close();
      rmSync(profile, { recursive: true, force: true });
    },
  };
}

async function runRow(engine, settings, name, log) {
  const definition = ROWS[name];
  const persistent = definition.persistent && settings.browser === "chromium" ? await launchPersistent(engine, settings, name, definition) : null;
  const browser = persistent ?? (await launch(engine, settings, definition.firefoxUserPrefs));
  try {
    const probe = new Probe(persistent ? null : browser, settings.browser, ROWS[name].userAgent, log);
    probe.persistentContext = persistent?.context ?? null;
    probe.settings = settings;
    probe.savesBy = settings.savesBy;
    // A row of the midi group plays the browser's MIDI with the stand-in, unless it names the
    // real ports, as does a row of another group that names the stand-in; `permissions` are
    // Chromium's, granted to the page's origin.
    const standIn = definition.group === "midi" ? definition.standIn !== false : Boolean(definition.standIn);
    probe.midiStandIn = standIn ? { ...definition.standIn, sendsNothing: settings.midiSendsNothing } : null;
    probe.permissions = definition.permissions ?? null;
    // A site control changes the site's page alone; a row of another group is never run under one.
    probe.siteControl = definition.group === "site" && settings.siteControl ? SITE_CONTROLS[settings.siteControl] : null;
    probe.ToolingFailure = ToolingFailure;
    let timer;
    // A row that walks every stop several times says so by a deadline of its own.
    const rowDeadline = (ROWS[name].deadlineSeconds ?? ROW_DEADLINE_MILLISECONDS / 1000) * 1000;
    const deadline = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error(`the row outlived its ${rowDeadline / 1000} s deadline`)), rowDeadline);
    });
    const row = (async () => {
      if (ROWS[name].opens !== false) await probe.open(rowUrl(settings, ROWS[name]), { untouched: Boolean(ROWS[name].untouched) });
      await ROWS[name].run(probe);
    })();
    const everyReasonSaid = new Promise((resolve) => {
      probe.everyReasonSaid = () => resolve(EVERY_REASON_SAID);
    });
    // A row stopped by its deadline, or once a control's reasons are said, goes on failing as the
    // browser closes under it; that is not a second result.
    row.catch(() => {});
    try {
      if ((await Promise.race([row, deadline, everyReasonSaid])) === EVERY_REASON_SAID) log("   (stopped: every reason given has been said)");
    } catch (error) {
      // A row the tooling refuses is not judged: the run stops as the tooling's failure.
      if (error instanceof ToolingFailure) throw error;
      probe.fail(`the row stopped: ${error.message.split("\n")[0]}`);
    } finally {
      clearTimeout(timer);
    }
    for (const error of probe.errors) probe.fail(error);
    return probe.failures;
  } finally {
    await browser.close();
  }
}

async function main() {
  const settings = parseArguments(process.argv.slice(2));
  const playwright = loadPlaywright();
  const engine = settings.browser === "firefox" ? playwright.firefox : playwright.chromium;
  if (settings.howThePageSaves) {
    console.log(`the page saves by ${await howThePageSaves(engine, settings)}`);
    return 0;
  }
  let names = selectedRows(settings);
  if (settings.withoutHeavy && !settings.rows) {
    for (const name of rowsOfTheGroup(settings).filter((name) => ROWS[name].heavy)) {
      console.log(`\n################ NOT RUN: ${name}: ${ROWS[name].title} — heavy, and this run is without the heavy rows`);
    }
  }
  // How the page saves is the page's to say, not the browser's name's: asked of the gate's bundle
  // once, before any row that runs by it.
  if (names.some((name) => ROWS[name].savesBy || ROWS[name].asksHowThePageSaves)) {
    settings.savesBy = await howThePageSaves(engine, settings);
    console.log(`## ${settings.browser}: the page saves by ${settings.savesBy}`);
    for (const name of names.filter((name) => ROWS[name].savesBy && !ROWS[name].savesBy.includes(settings.savesBy))) {
      console.log(`\n################ NOT RUN in ${settings.browser}: ${name}: ${ROWS[name].title} — only where the page saves by ${ROWS[name].savesBy.join(" or ")}`);
    }
    names = names.filter((name) => !ROWS[name].savesBy || ROWS[name].savesBy.includes(settings.savesBy));
  }
  // Before any row that plays or listens: the tap hears an oscillator and nothing without one,
  // and the browser has an audio server to play to — without one, Firefox's context never starts,
  // and the rows are refused, not failed.
  if (names.some((name) => ["page", "mixer", "keyboard", "pads", "synth", "playing", "midi", "worker", "files", "recover", "zip", "sounds", "site"].includes(ROWS[name].group))) {
    await preflightTheTap(engine, settings, (line) => console.log(line), ToolingFailure);
  }
  // A row through the machine's own MIDI Through port on a machine that has none is not run,
  // and says so loudly; one with anything subscribed to it is refused. The row checks again
  // itself, just before the page asks.
  const realPorts = names.filter((name) => ROWS[name].realPort);
  if (realPorts.length && !midiThroughIsClear((line) => console.log(line), ToolingFailure)) {
    for (const name of realPorts) {
      console.log(`\n################ NOT RUN: ${name}: this machine has no MIDI Through port (load snd-seq-dummy to run it)`);
    }
    names = names.filter((name) => !ROWS[name].realPort);
  }
  // A row that only one browser has the means for is not run in the other, and says so.
  for (const name of names.filter((name) => ROWS[name].browsers && !ROWS[name].browsers.includes(settings.browser))) {
    console.log(`\n################ NOT RUN in ${settings.browser}: ${name}: ${ROWS[name].title} — ${ROWS[name].browsers.join(" and ")} only`);
  }
  names = names.filter((name) => !ROWS[name].browsers || ROWS[name].browsers.includes(settings.browser));
  let failed = 0;
  for (const name of names) {
    console.log(`\n## ${settings.browser}: ${name} — ${ROWS[name].title}`);
    if (settings.browser === "firefox") {
      console.log("   (Firefox: Playwright's computation of the focused element; the real tree is the sitting's)");
    }
    if (ROWS[name].sitting) console.log(`   (the sitting's: ${ROWS[name].sitting})`);
    if (ROWS[name].userAgent) console.log(`   (as a Mac: ${ROWS[name].userAgent})`);
    const served = { gate: "the gate's bundle", site: "the site's page, the visitor's bundle" }[ROWS[name].bundle] ?? "the visitor's bundle";
    console.log(`   (on ${served}${ROWS[name].fixture ? `, from ${ROWS[name].fixture}.evil` : ""})`);
    const started = Date.now();
    const failures = await runRow(engine, settings, name, (line) => console.log(line));
    const seconds = Math.round((Date.now() - started) / 1000);
    if (failures.length === 0) console.log(`PASSED: ${name} (${seconds} s)`);
    else {
      console.log(`FAILED ROW: ${name} (${seconds} s)`);
      failed += 1;
    }
  }
  console.log(`\n${settings.browser}: ${names.length - failed} of ${names.length} rows held`);
  return failed > 0 ? 1 : 0;
}

// The exit status is set, not forced: output still being written when the process ends is the
// line a negative control looks for.
main().then(
  (status) => {
    process.exitCode = status;
  },
  (error) => {
    console.error(
      error instanceof ToolingFailure
        ? `web-app-probe: the tooling failed: ${error.message}`
        : `web-app-probe: ${error.stack}`,
    );
    process.exitCode = 2;
  },
);
