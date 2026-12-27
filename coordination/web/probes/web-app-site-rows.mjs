// The rows of the site's page: the visitor's bundle as the site serves it, from its own versioned
// directory, in the site's application layout, under the site's banner, navigation and footer.
// They are the site's own rows, not the application's rows aimed at another address: each enters
// by an explicit anchor — the page's heading focused, then Tab — and reads the bundle's address
// from the page's midi-evil-bundle meta and the ids the site needs from the shell.json the page
// carries, as the page's own loader does. web-app-probe.mjs runs them, each in a fresh page of a
// fresh context, against the site's built dist/ that web-app-gate.sh serves.
//
// Four negative controls live here too, each a change to the page made before its scripts run,
// named by the probe's --site-control: the workstation's worker, and its live sound, started from
// beside the page,
// the failed state left showing the editor, and the gate's bundle served where the visitor's is.

import { expectALetterHeardWithinReason, showTheKeyboard } from "./web-app-keyboard-rows.mjs";
import { newProjectFromTheMenu, plain, ROWS as EARLIER_ROWS } from "./web-app-rows.mjs";
import { playAndHear } from "./web-app-playing-rows.mjs";

// The loader's sentences, which the page writes when the workstation never runs.
const NO_WEBGL2 = "MIDI Evil needs WebGL2, which this browser did not give.";
const NOT_STARTED = "MIDI Evil did not start.";
// The page's own deadline for a start, and a margin past it for a row waiting on the state it
// publishes when it passes.
const PAGE_DEADLINE_MILLISECONDS = 60000;
const FAILED_WITHIN_MILLISECONDS = PAGE_DEADLINE_MILLISECONDS + 20000;
// Every query the gate's bundle obeys, each with a value that would change what it does.
const GATE_QUERY = [
  "fixture=twins", "shows=desktop", "give=large-kit", "files-control=export-marks-saved",
  "picker=refuses", "save-to=download", "download=slow", "read=never", "write=fails",
  "route=draft-pulse",
].join("&");
// How long a hidden page is held past the page's deadline before it is shown.
const HIDDEN_PAST_THE_DEADLINE_MILLISECONDS = PAGE_DEADLINE_MILLISECONDS + 5000;
// The site's text sizes, the page's own first, and the narrowest phone the site is held to.
const TEXT_SIZES = ["100%", "125%", "200%"];
const PHONE = { width: 320, height: 568 };

// Installed before the page's own scripts: every write any live region receives, with the id of
// the region it was written to, from the document's first node on. The probe's own record starts
// when the document has loaded, after the page's loader may already have failed the start.
function recordEveryLiveWrite() {
  window.midiEvilSiteWrites = [];
  new MutationObserver((records) => {
    for (const record of records) {
      const node = record.target.nodeType === Node.ELEMENT_NODE ? record.target : record.target.parentElement;
      const live = node?.closest("[aria-live]");
      if (live) window.midiEvilSiteWrites.push({ id: live.id, text: live.textContent });
    }
  }).observe(document, { childList: true, characterData: true, subtree: true });
}

// Installed before the page's own scripts: the address of each file of the live sound the page asks
// for, whichever call asks.
function recordWhatTheLiveSoundAsksFor() {
  window.midiEvilLiveSoundAsked = [];
  const note = (address) => {
    const whole = new URL(String(address?.url ?? address), document.baseURI);
    if (/\/(live-worklet\.js|evil_live_worklet\.wasm)$/.test(whole.pathname)) window.midiEvilLiveSoundAsked.push(whole.href);
  };
  const addModule = AudioWorklet.prototype.addModule;
  AudioWorklet.prototype.addModule = function (address, ...rest) {
    note(address);
    return addModule.call(this, address, ...rest);
  };
  const fetchIt = window.fetch;
  window.fetch = function (address, ...rest) {
    note(address);
    return fetchIt.call(this, address, ...rest);
  };
}

// What the page says of itself: the shell's description the page carries, the bundle's address
// its meta names, the start's state, the current element and the live region's writes so far.
function readTheSite() {
  const described = JSON.parse(document.querySelector(".midi-evil-play")?.dataset.shell ?? "{}");
  const canvas = document.getElementById(described.canvas);
  return {
    described,
    // Read through the head, not the document, which a control may answer for differently.
    base: document.head.querySelector('meta[name="midi-evil-bundle"]')?.content ?? null,
    state: canvas?.getAttribute(described.startAttribute) ?? null,
    current: document.getElementById(described.current)?.textContent ?? null,
    writes: (window.midiEvilSiteWrites ?? []).filter((write) => write.id === described.live).map((write) => write.text),
    reached: canvas?.dataset.buildIdentity ?? "",
  };
}

// The negative controls, by the name the gate gives the probe, each applied to a fresh page
// before it loads.
const withoutTheBundlesAddress = (page) =>
  page.addInitScript(() => {
    const find = Document.prototype.querySelector;
    let asked = 0;
    document.querySelector = function (selector) {
      if (selector.includes("midi-evil-bundle") && asked++ > 0) return null;
      return find.call(this, selector);
    };
  });

export const SITE_CONTROLS = {
  // The workstation reads no bundle address, as if the page named none, so its worker, and its
  // live sound, are started beside the page; the page's loader reads it first and still finds
  // the application.
  "worker-from-the-page": withoutTheBundlesAddress,
  "live-worklet-from-the-page": withoutTheBundlesAddress,
  // A canvas whose hidden state is never set: the failed start leaves the editor showing.
  "failed-state-shown": (page) =>
    page.addInitScript(() => {
      const hidden = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "hidden");
      Object.defineProperty(HTMLElement.prototype, "hidden", {
        configurable: true,
        get: hidden.get,
        set(value) {
          if (value && this instanceof HTMLCanvasElement) return;
          hidden.set.call(this, value);
        },
      });
    }),
  // The gate's bundle answered for every file of the visitor's.
  "gate-bundle-served": (page, settings) =>
    page.route(/\/midi-evil\/v\d+\/(evil_web\.js|evil_web_bg\.wasm|worker\.js|evil_render_worker\.js|evil_render_worker_bg\.wasm|live-worklet\.js|evil_live_worklet\.wasm)(\?.*)?$/, async (route) => {
      const name = new URL(route.request().url()).pathname.split("/").at(-1);
      route.fulfill({ response: await route.fetch({ url: new URL(name, settings.gateUrl).href }) });
    }),
};

// A fresh page of the site, with every live write recorded from its first node; `before` runs on
// the page before it loads, after the control the gate asked for.
async function openTheSite(probe, { query = "", viewport, waitForEditor = true, before = null } = {}) {
  await probe.open(`${probe.settings.siteUrl}${query}`, {
    viewport,
    waitForEditor,
    before: async (page) => {
      await page.addInitScript(recordEveryLiveWrite);
      if (probe.siteControl) await probe.siteControl(page, probe.settings);
      if (before) await before(page);
    },
  });
}

// The explicit entry anchor every site row enters by: the page's heading, focused as Leave the
// editor focuses it; the next Tab is the shell's first stop.
async function fromTheHeading(probe) {
  const { described } = await probe.page.evaluate(readTheSite);
  await probe.page.evaluate((id) => document.getElementById(id).focus(), described.heading.id);
  await probe.settle();
  const state = await probe.read();
  probe.check(state.activeId === described.heading.id, `the heading did not take the focus: ${state.activeId}`);
  return state;
}

// Waits for the start to end, as the page publishes it on the canvas.
async function waitForTheStartToEnd(probe, milliseconds = FAILED_WITHIN_MILLISECONDS) {
  await probe.page.waitForFunction(
    () => {
      const described = JSON.parse(document.querySelector(".midi-evil-play")?.dataset.shell ?? "{}");
      const state = document.getElementById(described.canvas)?.getAttribute(described.startAttribute);
      return state === "started" || state === "failed";
    },
    null,
    { timeout: milliseconds },
  );
  return probe.page.evaluate(readTheSite);
}

// What a failed start leaves: the reason said once, in the current element and the live region;
// the editor and the stops around it hidden; the notes' button, the notes and the desktop panel
// there; and Tab from the heading meeting nothing inert.
async function expectFailedSaying(probe, sentence, label) {
  const site = await probe.page.evaluate(readTheSite);
  probe.check(site.state === "failed", `${label}: the start is ${site.state}, not failed`);
  probe.check(site.current === sentence, `${label}: the current element says ${JSON.stringify(site.current)}, not ${JSON.stringify(sentence)}`);
  probe.check(
    site.writes.length === 1 && site.writes[0] === sentence,
    `${label}: the live region was written ${JSON.stringify(site.writes)}, not once with ${JSON.stringify(sentence)}`,
  );
  const shown = await probe.page.evaluate(({ described }) => {
    const shell = document.getElementById(described.canvas).parentElement;
    const hiddenOf = (element) => element.hidden || getComputedStyle(element).display === "none";
    const canvas = document.getElementById(described.canvas);
    return {
      canvas: hiddenOf(canvas),
      sentinels: [...shell.querySelectorAll('[tabindex="0"]')].filter((element) => element.classList.contains("visually-hidden")).map(hiddenOf),
      leave: [...shell.querySelectorAll("button")].map((button) => ({ text: button.textContent, hidden: hiddenOf(button) })),
      desktop: !hiddenOf(document.querySelector(".midi-evil-desktop")),
      textEntry: Boolean(document.querySelector("body > input[aria-describedby]")),
    };
  }, site);
  probe.log(`    ${label}: ${JSON.stringify(shown)}`);
  probe.check(shown.canvas, `${label}: in the failed state the canvas is not hidden`);
  probe.check(shown.sentinels.length === 2 && shown.sentinels.every(Boolean), `${label}: in the failed state the editor's sentinels are not hidden: ${JSON.stringify(shown.sentinels)}`);
  const leave = shown.leave.find((button) => button.text === "Leave the editor");
  const whole = shown.leave.find((button) => button.text === "Full description");
  probe.check(whole?.hidden === true, `${label}: in the failed state Full description is still shown`);
  const notesButton = shown.leave.find((button) => button.text.startsWith("Keyboard notes"));
  probe.check(leave?.hidden === true, `${label}: in the failed state Leave the editor is not hidden`);
  probe.check(notesButton?.hidden === false, `${label}: in the failed state the notes' button is hidden`);
  probe.check(shown.desktop, `${label}: in the failed state the desktop panel is not shown`);
  probe.check(!shown.textEntry, `${label}: the editor started behind the failed state: its text entry is in the page`);
  // Tab from the heading: the notes' button, then the desktop panel's link, then the footer.
  await fromTheHeading(probe);
  const stops = [];
  for (let count = 0; count < 3; count += 1) {
    await probe.page.keyboard.press("Tab");
    stops.push(await probe.page.evaluate(() => {
      const active = document.activeElement;
      return `${active.tagName.toLowerCase()} ${active.closest(".midi-evil-desktop") ? "in the desktop panel" : active.closest("footer") ? "in the footer" : ""} ${active.textContent.trim().slice(0, 40)}`.trim();
    }));
  }
  probe.log(`    ${label}: Tab from the heading reaches ${JSON.stringify(stops)}`);
  probe.check(stops[0].startsWith("button") && stops[0].includes("Keyboard notes"), `${label}: Tab from the heading reached ${stops[0]}, not the notes' button`);
  probe.check(stops[1].includes("in the desktop panel"), `${label}: the stop after the notes' button is ${stops[1]}, not the desktop panel's link`);
  probe.check(stops[2].includes("in the footer"), `${label}: the stop after the desktop panel is ${stops[2]}, not the footer`);
}

// The console errors a row brings about on purpose, which the probe would otherwise count against
// it: each of `fragments` must have been logged, and a browser's own report of the refused
// request, which Chromium logs and Firefox does not, may have been.
const REFUSED_REQUEST = "Failed to load resource";
function expectConsoleErrors(probe, label, ...fragments) {
  for (const fragment of fragments) {
    probe.check(probe.errors.some((error) => error.includes(fragment)), `${label}: the console never logged ${JSON.stringify(fragment)}`);
  }
  probe.errors = probe.errors.filter((error) => ![...fragments, REFUSED_REQUEST].some((fragment) => error.includes(fragment)));
}

// Holds every request for `pattern` from the moment the page opens; `release` lets them go on.
function holding(pattern) {
  const held = [];
  let released = false;
  return {
    before: (page) =>
      page.route(pattern, (route) => {
        if (released) route.continue();
        else held.push(route);
      }),
    release() {
      released = true;
      for (const route of held.splice(0)) route.continue();
    },
  };
}

// A start held past the page's deadline, then let go: the page fails it, once; the workstation,
// once it has run, starts nothing behind the panel and says nothing more. `meanwhile` runs on the
// page while the start is held.
async function aStartPastTheDeadline(probe, label, meanwhile = null, consoleErrors = []) {
  const wasm = holding("**/evil_web_bg.wasm");
  try {
    await openTheSite(probe, { waitForEditor: false, before: wasm.before });
    if (meanwhile) await meanwhile();
    await waitForTheStartToEnd(probe);
    await expectFailedSaying(probe, NOT_STARTED, `${label}, at the deadline`);
    wasm.release();
    // The workstation marks the canvas with its build as soon as it runs.
    await probe.page.waitForFunction(() => {
      const described = JSON.parse(document.querySelector(".midi-evil-play").dataset.shell);
      return Boolean(document.getElementById(described.canvas).dataset.buildIdentity);
    }, null, { timeout: 60000 });
    await probe.settle(300);
    await expectFailedSaying(probe, NOT_STARTED, `${label}, once the workstation ran`);
    expectConsoleErrors(probe, label, ...consoleErrors);
  } finally {
    wasm.release();
  }
}

// The site's page as served with `change` made to its HTML: what a page that names no bundle, or
// carries no shell, would be.
function servedChanged(probe, change) {
  const page = new URL(probe.settings.siteUrl).pathname;
  return (browserPage) =>
    browserPage.route((url) => url.pathname === page, async (route) => {
      const response = await route.fetch();
      route.fulfill({ response, body: change(await response.text()) });
    });
}

// Installed before the page's own scripts: the document reads as a background tab's, hidden,
// until `midiEvilShowThePage` shows it, as a browser does when the tab is brought forward.
function openedHidden() {
  let hidden = true;
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => (hidden ? "hidden" : "visible") });
  Object.defineProperty(document, "hidden", { configurable: true, get: () => hidden });
  window.midiEvilShowThePage = () => {
    hidden = false;
    document.dispatchEvent(new Event("visibilitychange"));
  };
}

// The page's layout at a size and a text size: the document never scrolls, nothing scrolls
// sideways, the canvas has height, and each of the canvas, the current element and Leave the
// editor is in the window when it, or the stop beside it, has the focus.
async function expectItFits(probe, where) {
  const measure = () =>
    probe.page.evaluate(() => {
      const described = JSON.parse(document.querySelector(".midi-evil-play").dataset.shell);
      const rect = (element) => element.getBoundingClientRect();
      const inView = (element) => {
        const bounds = rect(element);
        return bounds.top >= 0 && bounds.bottom <= window.innerHeight && bounds.left >= 0 && bounds.right <= window.innerWidth;
      };
      const canvas = document.getElementById(described.canvas);
      const current = document.getElementById(described.current);
      const workspace = document.querySelector("main");
      return {
        active: document.activeElement?.tagName.toLowerCase() + (document.activeElement?.textContent ? ` ${document.activeElement.textContent.trim().slice(0, 30)}` : ""),
        canvasHeight: rect(canvas).height,
        canvasInView: rect(canvas).top < window.innerHeight && rect(canvas).bottom > 0,
        currentInView: inView(current),
        activeInView: inView(document.activeElement),
        scroll: window.midiEvilGate.pageScroll(),
        sideways: document.documentElement.scrollWidth > document.documentElement.clientWidth || workspace.scrollWidth > workspace.clientWidth,
      };
    });
  await fromTheHeading(probe);
  let state = await probe.press("Tab", "Tab to the notes' button");
  state = await probe.press("Tab", "Tab into the editor");
  probe.check(state.activeId === "midi-evil-canvas", `${where}: Tab from the notes' button reached ${state.activeId}, not the editor`);
  const entered = await measure();
  probe.log(`    ${where}, the editor focused: ${JSON.stringify(entered)}`);
  probe.check(entered.canvasHeight > 0, `${where}: the canvas has no height`);
  probe.check(entered.canvasInView, `${where}: the focused canvas is out of the window`);
  for (let count = 0; count < 160 && state.activeId !== "midi-evil-leave"; count += 1) {
    state = await probe.press("Tab", "Tab", 20);
  }
  probe.check(state.activeId === "midi-evil-leave", `${where}: Tab through the editor never reached Leave the editor`);
  const leaving = await measure();
  probe.log(`    ${where}, Leave the editor focused: ${JSON.stringify(leaving)}`);
  probe.check(leaving.activeInView, `${where}: the focused Leave the editor is out of the window`);
  probe.check(leaving.currentInView, `${where}: the current element is out of the window beside the focused Leave the editor`);
  for (const measured of [entered, leaving]) {
    probe.check(measured.scroll.every((offset) => offset === 0), `${where}: the document or the body scrolled to ${measured.scroll}`);
    probe.check(!measured.sideways, `${where}: the page scrolls sideways`);
  }
}

export const SITE_ROWS = {
  "site-nine-steps": {
    title: "the nine steps on the site's page, entered from its heading",
    asksHowThePageSaves: true,
    opens: false,
    async run(probe) {
      await openTheSite(probe);
      await fromTheHeading(probe);
      await EARLIER_ROWS["nine-steps"].run(probe);
    },
  },

  "site-in-and-out": {
    title: "from the top of the site's page, past its skip link, navigation and text-size control, into the editor at its first stop; out at its last to Leave the editor and Full description and on to the footer, and back; Leave the editor returns the focus to the heading",
    opens: false,
    async run(probe) {
      await openTheSite(probe);
      const { described } = await probe.page.evaluate(readTheSite);
      const stops = [];
      let state = probe.last;
      for (let count = 0; count < 20 && state.activeId !== "midi-evil-canvas"; count += 1) {
        state = await probe.press("Tab", "Tab from the top of the page");
        stops.push(await probe.page.evaluate(() => {
          const active = document.activeElement;
          const landmark = active.closest("header, main, footer, nav")?.tagName.toLowerCase() ?? "body";
          return { id: active.id, landmark, text: active.textContent.trim().slice(0, 30) };
        }));
      }
      probe.log(`    the stops before the editor: ${JSON.stringify(stops)}`);
      probe.check(state.activeId === "midi-evil-canvas" && state.edge === "first", `Tab from the top never entered the editor at its first stop: ${state.activeId}, edge ${state.edge}`);
      probe.check(stops.some((stop) => stop.landmark === "header"), "Tab reached the editor without passing the site's banner");
      probe.check(stops.at(-2)?.text.startsWith("Keyboard notes"), `the stop before the editor is ${JSON.stringify(stops.at(-2))}, not the notes' button`);
      probe.expectWrites(state, [], "entering from the top of the page");
      await probe.expectFocus("About MIDI Evil, button");
      for (let count = 0; count < 300 && (state.activeId === "midi-evil-canvas" || state.activeId === "midi-evil-text-entry"); count += 1) {
        state = await probe.press("Tab", "Tab", 20);
      }
      probe.check(state.activeId === "midi-evil-leave", `Tab out at the editor's last stop reached ${state.activeId}, not Leave the editor`);
      state = await probe.press("Tab", "Tab past Leave the editor");
      probe.check(state.activeId === "midi-evil-whole-toggle", `Tab past Leave the editor reached ${state.activeId}, not Full description`);
      await probe.press("Tab", "Tab past Full description");
      const after = await probe.page.evaluate(() => document.activeElement.closest("footer") !== null);
      probe.check(after, "the stop after Full description is not in the site's footer");
      state = await probe.press("Shift+Tab", "Shift+Tab from the footer");
      probe.check(state.activeId === "midi-evil-whole-toggle", `Shift+Tab from the footer reached ${state.activeId}, not Full description`);
      state = await probe.press("Shift+Tab", "Shift+Tab past Full description");
      probe.check(state.activeId === "midi-evil-leave", `Shift+Tab past Full description reached ${state.activeId}, not Leave the editor`);
      state = await probe.press("Shift+Tab", "Shift+Tab into the editor from below");
      probe.check(state.activeId === "midi-evil-canvas" && (state.edge === "last" || state.edge === "both"), `Shift+Tab from Leave the editor came in at ${state.activeId}, edge ${state.edge}, not the last stop`);
      await probe.page.evaluate((id) => document.getElementById(id).focus(), "midi-evil-leave");
      state = await probe.press("Enter", "Enter on Leave the editor");
      probe.check(state.activeId === described.heading.id, `Leave the editor sent the focus to ${state.activeId}, not the heading`);
    },
  },

  "site-failed-without-webgl2": {
    title: "a browser that gives no WebGL2: the page says so once, hides the editor, and keeps the notes and the desktop panel",
    opens: false,
    async run(probe) {
      await openTheSite(probe, {
        waitForEditor: false,
        before: (page) =>
          page.addInitScript(() => {
            const getContext = HTMLCanvasElement.prototype.getContext;
            HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
              return kind === "webgl2" ? null : getContext.call(this, kind, ...rest);
            };
          }),
      });
      await waitForTheStartToEnd(probe);
      await expectFailedSaying(probe, NO_WEBGL2, "no WebGL2");
    },
  },

  "site-failed-import": {
    title: "the application that cannot be fetched: the page says it did not start, once, and hides the editor",
    opens: false,
    async run(probe) {
      await openTheSite(probe, { waitForEditor: false, before: (page) => page.route("**/evil_web.js", (route) => route.abort()) });
      await waitForTheStartToEnd(probe);
      await expectFailedSaying(probe, NOT_STARTED, "the import refused");
      expectConsoleErrors(probe, "the import refused", "MIDI Evil did not start: ");
    },
  },

  "site-no-bundle-named": {
    title: "a page that names no bundle, and one that carries no shell: each says it did not start, in words and on the console, and shows the desktop panel",
    opens: false,
    async run(probe) {
      await openTheSite(probe, {
        waitForEditor: false,
        before: servedChanged(probe, (html) => html.replace(/<meta name="midi-evil-bundle"[^>]*>/, "")),
      });
      await waitForTheStartToEnd(probe);
      await expectFailedSaying(probe, NOT_STARTED, "no bundle named");
      expectConsoleErrors(probe, "no bundle named", "MIDI Evil did not start: the page names no bundle");

      await openTheSite(probe, {
        waitForEditor: false,
        before: servedChanged(probe, (html) => html.replace(/ data-shell="[^"]*"/, "")),
      });
      await probe.page.waitForFunction(() => !document.querySelector(".midi-evil-desktop").hidden, null, { timeout: FAILED_WITHIN_MILLISECONDS });
      const said = await probe.page.evaluate(() => {
        const wrapper = document.querySelector(".midi-evil-play");
        return {
          status: wrapper.querySelector(':scope > p[role="status"]')?.textContent ?? null,
          textEntry: Boolean(document.querySelector("body > input[aria-describedby]")),
        };
      });
      probe.check(said.status === NOT_STARTED, `no shell: the page says ${JSON.stringify(said.status)}, not ${JSON.stringify(NOT_STARTED)}`);
      probe.check(!said.textEntry, "no shell: the editor started");
      expectConsoleErrors(probe, "no shell", "MIDI Evil did not start: the page holds no MIDI Evil shell");
    },
  },

  "site-hidden-past-the-deadline": {
    title: "a page opened in a background tab and left there past the page's deadline, then shown: the start goes on and the editor starts, nothing said of a failure",
    deadlineSeconds: 200,
    opens: false,
    async run(probe) {
      const wasm = holding("**/evil_web_bg.wasm");
      try {
        await openTheSite(probe, {
          waitForEditor: false,
          before: async (page) => {
            await page.addInitScript(openedHidden);
            await wasm.before(page);
          },
        });
        // Nothing the page publishes marks time not passing: the row watches the start for as
        // long as the page's deadline and more, and it must stay loading throughout.
        const until = Date.now() + HIDDEN_PAST_THE_DEADLINE_MILLISECONDS;
        let site = await probe.page.evaluate(readTheSite);
        while (Date.now() < until && site.state === "loading") {
          await probe.settle(1000);
          site = await probe.page.evaluate(readTheSite);
        }
        probe.check(site.state === "loading", `hidden past the deadline: the start is ${site.state}, not still loading: ${JSON.stringify(site.current)}`);
        await probe.page.evaluate(() => window.midiEvilShowThePage());
        wasm.release();
        site = await waitForTheStartToEnd(probe);
        probe.check(site.state === "started", `shown: the start ended ${site.state}: ${JSON.stringify(site.current)}`);
        probe.check(!site.writes.includes(NOT_STARTED) && site.current !== NOT_STARTED, `shown: the page said it did not start: ${JSON.stringify(site.writes)}`);
        probe.check(await probe.page.evaluate(() => document.querySelector(".midi-evil-desktop").hidden), "shown: the desktop panel is shown beside a started editor");
      } finally {
        wasm.release();
      }
    },
  },

  "site-slow-start-would-succeed": {
    title: "a start held past the page's deadline that would then succeed: one sentence, and no editor behind the panel",
    deadlineSeconds: 200,
    opens: false,
    async run(probe) {
      await aStartPastTheDeadline(probe, "a slow start");
    },
  },

  "site-slow-start-would-fail": {
    title: "a start held past the page's deadline that would then fail of its own: one sentence, the workstation's not said again",
    deadlineSeconds: 200,
    opens: false,
    async run(probe) {
      await aStartPastTheDeadline(
        probe,
        "a slow start that then fails",
        () =>
          // The address the workstation reads once it runs, made one it refuses.
          probe.page.evaluate(() => {
            const meta = document.querySelector('meta[name="midi-evil-bundle"]');
            meta.content = meta.content.replace(/\/$/, "");
          }),
        // The workstation's own failure reaches the console, though the page says nothing more.
        ["does not end in a slash"],
      );
    },
  },

  "site-notes-without-the-application": {
    title: "the notes open and close with the application's import refused",
    opens: false,
    async run(probe) {
      await openTheSite(probe, { waitForEditor: false, before: (page) => page.route("**/evil_web.js", (route) => route.abort()) });
      await waitForTheStartToEnd(probe);
      expectConsoleErrors(probe, "the import refused", "MIDI Evil did not start: ");
      await fromTheHeading(probe);
      let state = await probe.press("Tab", "Tab to the notes' button");
      const toggle = () =>
        probe.page.evaluate(() => {
          const button = document.activeElement;
          const notes = document.getElementById(button.getAttribute("aria-controls"));
          return { expanded: button.getAttribute("aria-expanded"), shown: notes && !notes.hidden, text: button.textContent };
        });
      probe.check((await toggle()).text.startsWith("Keyboard notes"), `the stop after the heading is ${state.activeId}, not the notes' button`);
      state = await probe.press("Enter", "Enter on the notes' button");
      const opened = await toggle();
      probe.check(opened.expanded === "true" && opened.shown, `the notes did not open: ${JSON.stringify(opened)}`);
      state = await probe.press("Enter", "Enter again");
      const closed = await toggle();
      probe.check(closed.expanded === "false" && !closed.shown, `the notes did not close: ${JSON.stringify(closed)}`);
    },
  },

  "site-leave-unsaved-by-a-link": {
    title: "unsaved work, then a click on the site's own navigation: the browser asks before the page is left, and stays when told to",
    opens: false,
    async run(probe) {
      await openTheSite(probe);
      await fromTheHeading(probe);
      await newProjectFromTheMenu(probe);
      await probe.pressUntil("Tab", "+ Add track, button");
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Synth track, button");
      const added = await probe.press("Enter");
      probe.check(added.unsaved, "adding a track did not leave unsaved work");
      const address = probe.page.url();
      const asked = new Promise((resolve) => {
        probe.page.once("dialog", async (dialog) => {
          const kind = dialog.type();
          await dialog.dismiss();
          resolve(kind);
        });
      });
      await probe.page.getByRole("navigation", { name: "Studio" }).getByRole("link").first().click({ noWaitAfter: true });
      const kind = await Promise.race([asked, new Promise((resolve) => setTimeout(() => resolve("none"), 10000))]);
      probe.check(kind === "beforeunload", `a click on the site's navigation with unsaved work: the browser asked ${kind}, not before unloading`);
      await probe.settle(300);
      probe.check(probe.page.url() === address, `the page was left: ${probe.page.url()}`);
    },
  },

  "site-fits": {
    title: "at 320 by 568, with the site's text at 100%, 125% and 200%: the document never scrolls and nothing scrolls sideways; the canvas has height; the editor, the current element and Leave the editor are in the window when focused",
    deadlineSeconds: 200,
    opens: false,
    async run(probe) {
      for (const textSize of TEXT_SIZES) {
        await openTheSite(probe, { viewport: PHONE });
        await probe.page.evaluate((size) => {
          document.documentElement.style.fontSize = size;
        }, textSize);
        await probe.settle();
        await expectItFits(probe, `${PHONE.width} by ${PHONE.height}, text at ${textSize}`);
      }
    },
  },

  "keyboard-from-the-sites-page": {
    title: "a letter heard in the Keyboard view on the site's page, the live sound's script and module asked for from the bundle's directory, as this release's, beside which another release is served",
    opens: false,
    async run(probe) {
      await openTheSite(probe, { before: (page) => page.addInitScript(recordWhatTheLiveSoundAsksFor) });
      const { base } = await probe.page.evaluate(readTheSite);
      const bundle = new URL(base, probe.page.url()).href;
      await fromTheHeading(probe);
      await newProjectFromTheMenu(probe);
      await showTheKeyboard(probe);
      await probe.page.waitForFunction(() => window.midiEvilLiveSoundAsked.length === 2, null, { timeout: 10000 }).catch(() => {});
      const asked = await probe.page.evaluate(() => window.midiEvilLiveSoundAsked);
      const files = asked.map((address) => new URL(address).pathname.split("/").at(-1));
      probe.check(["live-worklet.js", "evil_live_worklet.wasm"].every((file) => files.includes(file)), `the live sound asked for ${JSON.stringify(asked)}, not for its two files`);
      for (const [index, address] of asked.entries()) {
        const file = files[index];
        probe.check(address.startsWith(bundle), `the live sound's ${file} was asked for from ${address}, not from the bundle's ${bundle}`);
        probe.check(new URL(address).search.startsWith("?midi-evil-build-"), `the live sound's ${file} was asked for as ${address}, without its release`);
      }
      await expectALetterHeardWithinReason(probe);
    },
  },

  "site-play-heard": {
    title: "Play heard on the site's page, the worker started from the bundle's directory, which is not the page's, beside which another release is served",
    opens: false,
    async run(probe) {
      const workers = [];
      await openTheSite(probe, { before: (page) => page.on("worker", (worker) => workers.push(worker.url())) });
      const { base, described } = await probe.page.evaluate(readTheSite);
      const bundle = new URL(base, probe.page.url()).href;
      probe.check(!probe.page.url().startsWith(bundle), `the page ${probe.page.url()} is in the bundle's directory ${bundle}`);
      await fromTheHeading(probe);
      await newProjectFromTheMenu(probe);
      await probe.pressUntil("Alt+PageDown", "Song,");
      await probe.press("Enter", "Enter, into the roll");
      for (let count = 0; count < 4; count += 1) await probe.press("Enter", "Enter, a note");
      await playAndHear(probe, "Space, to play on the site's page");
      probe.log(`    workers: ${JSON.stringify(workers)}`);
      // Firefox names a worker by the address as it was written, Chromium by the one it resolved.
      const renderWorkers = workers
        .map((url) => new URL(url, probe.page.url()).href)
        .filter((url) => new URL(url).pathname.endsWith("/worker.js"));
      probe.check(renderWorkers.length > 0, "Play started no worker");
      for (const url of renderWorkers) {
        probe.check(url.startsWith(bundle), `the worker was started from ${url}, not from the bundle's ${bundle}`);
      }
      probe.check(described.version && base.endsWith(`/${described.version}/`), `the page names ${base}, not its shell's ${described.version}`);
    },
  },

  "site-visitor-ignores-the-gate": {
    title: "the site's bundle ignores every query the gate's obeys and holds neither of the gate's markers, read from the bundle's own address",
    opens: false,
    async run(probe) {
      await openTheSite(probe, { query: `?${GATE_QUERY}` });
      const marked = await probe.page.evaluate(() => {
        const described = JSON.parse(document.querySelector(".midi-evil-play").dataset.shell);
        const canvas = document.getElementById(described.canvas);
        return {
          attributes: canvas.getAttributeNames().filter((name) => name.startsWith("data-gate")),
          functions: Object.keys(window).filter((name) => name.startsWith("midiEvilGate") && typeof window[name] === "function"),
        };
      });
      probe.check(marked.attributes.length === 0, `the site's canvas carries the gate's ${marked.attributes.join(", ")}`);
      probe.check(marked.functions.length === 0, `the site's page has the gate's ${marked.functions.join(", ")}`);
      await fromTheHeading(probe);
      await probe.press("Tab", "Tab to the notes' button");
      await probe.press("Tab", "Tab into the editor");
      const named = await probe.pressUntil("Tab", "Project name");
      probe.check(plain(named.current).endsWith("text field, Untitled"), `?fixture=twins opened a project in the site's bundle: ${named.current}`);
      // Past the side panel, whose edge only the desktop draws.
      for (let count = 0; count < 60; count += 1) {
        const text = plain((await probe.press("Tab")).current);
        if (text.startsWith("Side panel width")) probe.fail(`?shows=desktop drew ${text} in the site's bundle`);
      }
      const { base } = await probe.page.evaluate(readTheSite);
      const carried = await probe.page.evaluate(
        async ([address, markers]) => {
          const holds = async (name, text) => {
            const response = await fetch(new URL(name, new URL(address, location.href)).href, { cache: "no-store" });
            if (response.status !== 200) return { name, status: response.status };
            const bytes = new Uint8Array(await response.arrayBuffer());
            const wanted = new TextEncoder().encode(text);
            outer: for (let index = 0; index + wanted.length <= bytes.length; index += 1) {
              for (let offset = 0; offset < wanted.length; offset += 1) {
                if (bytes[index + offset] !== wanted[offset]) continue outer;
              }
              return { name, status: 200, holds: true };
            }
            return { name, status: 200, holds: false };
          };
          return [await holds("evil_web_bg.wasm", markers.application), await holds("evil_render_worker_bg.wasm", markers.worker)];
        },
        [base, { application: probe.settings.marker, worker: probe.settings.workerMarker }],
      );
      probe.log(`    the bundle's files: ${JSON.stringify(carried)}`);
      probe.check(Boolean(probe.settings.marker) && Boolean(probe.settings.workerMarker), "the probe was given no markers");
      for (const file of carried) {
        probe.check(file.status === 200, `${file.name} at the bundle's address answered ${file.status}`);
        probe.check(file.holds === false, `the visitor's ${file.name} carries the gate's marker`);
      }
    },
  },
};
