// The rows about the page itself and about what the browser build leaves out, and the one row the
// keys-and-bridge group was owed. All of them run on the visitor's bundle: what a visitor gets is
// what they judge. web-app-probe.mjs runs them.

import { playAndHear } from "./web-app-playing-rows.mjs";
import { enterTheEditor, isAPhone, newProjectFromTheMenu, plain, walkEveryStop } from "./web-app-rows.mjs";

// What the browser build leaves out, as the desktop names each on its control, and the stops only
// a pointer could drag. A current element beginning with any of these is a removed thing reached.
const LEFT_OUT = [
  "Record microphone into Osc A", "Relink MIDI…",
];
const DRAGGED_ONLY = ["title bar", "Side panel width", "Automation panel height"];

// What the page's desktop-only list must name: one line for each thing the browser leaves out.
const DESKTOP_ONLY = [
  "Recording the microphone into a synth patch",
  "Relinking the MIDI file", "Moving a window by its title bar",
  "Resizing the side panel or the Automation panel",
];
// What the desktop-only list named before the browser showed it.
const NOW_SHOWN = [
  "Importing a MIDI file", "Exporting MIDI", "Rendering a WAV", "The export row",
  "Recovering a rhythm from a WAV file", "Rendering track stems and arrangement parts",
  "Loading sound files", "automation lanes", "The Mixer", "The Keyboard view", "The Pads view",
  "The Synth view", "Level meters that move while the song plays",
];
// Every chord of the browser's table. None is refused: Space and B play in the browser too.
const BROWSER_CHORDS = [
  "Control+S: ", "Control+Z: ", "Control+Shift+Z: ", "Control+Y: ", "Space: ", "Alt+Page Down: ", "Alt+Page Up: ",
  "Left: ", "Right: ", "Up: ", "Down: ", "Home: ", "End: ", "Control+Left: ", "Control+Right: ",
  "Page Up: ", "Page Down: ", "Shift+Up: ", "Shift+Down: ", "Shift+Left: ", "Shift+Right: ", "Enter: ", "Delete: ", "Escape: ", "B: ", "I: ",
];
const REFUSAL_SUFFIX = "not in the browser build yet";
const KEPT_BY_A_BROWSER = ["F6", "Alt+Left", "Alt+Right", "Control+N", "Control+O"];

// A stop whose description takes one line at every size the layout row opens.
const SHORT_STOP = "Project, button";
// The same on a phone, whose Project is behind More.
const SHORT_STOP_ON_A_PHONE = "More, toggle button";
const shortStop = async (probe) => ((await isAPhone(probe)) ? SHORT_STOP_ON_A_PHONE : SHORT_STOP);

// What the current element and the canvas above it measure at a stop called `at`: the canvas's
// height; the current element's, in lines of its own line height; and the lines its text takes and
// its first sentence takes (to the first ". ", the control's name, role and state), counted by the
// tops of their line boxes, since the element's height is reserved and says nothing of its text.
function measureTheEcho(probe, at) {
  return probe.page.evaluate((stop) => {
    const current = document.getElementById("midi-evil-current");
    const text = current.textContent;
    const linesTo = (end) => {
      const range = document.createRange();
      range.selectNodeContents(current);
      if (current.firstChild?.nodeType === Node.TEXT_NODE) range.setEnd(current.firstChild, end);
      return new Set([...range.getClientRects()].map((line) => Math.round(line.top))).size;
    };
    const sentenceStop = text.indexOf(". ");
    return {
      at: stop,
      canvas: document.getElementById("midi-evil-canvas").getBoundingClientRect().height,
      currentLines: current.getBoundingClientRect().height / parseFloat(getComputedStyle(current).lineHeight),
      textLines: linesTo(text.length),
      firstSentenceLines: linesTo(sentenceStop < 0 ? text.length : sentenceStop + 1),
      text: text.slice(0, 60),
    };
  }, at);
}

// A stop's name is the current element's text up to its first comma: a window's title bar is
// "Sound library, title bar, …", and the Keyboard notes' own text, which names the title bar as
// desktop-only, is not one.
function leftOutIn(current) {
  const text = plain(current);
  if (/^[^,]+, title bar,/.test(text)) return "title bar";
  return [...LEFT_OUT, ...DRAGGED_ONLY].find((name) => text === name || text.startsWith(`${name},`));
}

// Every stop of the editor as it now is, failing on any removed thing and recording each stop's
// text.
function walk(probe, where, seen) {
  return walkEveryStop(probe, where, (state) => {
    seen.push(plain(state.current));
    const found = leftOutIn(state.current);
    if (found) probe.fail(`the walk reached ${found}, which the browser leaves out (${where})`);
  });
}

// The application's page with its head given `meta`, served at `address`, and its module script
// importing the application from `application` when that is named.
function servedWith(probe, address, meta, application = null) {
  return (page) =>
    page.route(address, async (route) => {
      const response = await route.fetch({ url: probe.settings.url });
      let html = (await response.text()).replace("</head>", `${meta}\n</head>`);
      if (application) html = html.replace('import init from "./evil_web.js";', `import init from "${application}";`);
      await route.fulfill({ response, body: html });
    });
}

// From a new project, a note in the roll and Space: heard, and every worker the page started is
// at `expected`'s directory.
async function playedWithWorkersFrom(probe, workers, expected, where) {
  await newProjectFromTheMenu(probe);
  await probe.pressUntil("Alt+PageDown", "Song,");
  await probe.press("Enter", "Enter, into the roll");
  await probe.press("Enter", "Enter, a note");
  await playAndHear(probe, `Space, to play, ${where}`);
  probe.log(`    ${where}: workers ${JSON.stringify(workers)}`);
  // Firefox names a worker by the address as it was written, Chromium by the one it resolved.
  const render = workers
    .map((url) => new URL(url, probe.page.url()).href)
    .filter((url) => new URL(url).pathname.endsWith("/worker.js"));
  probe.check(render.length > 0, `${where}: Play started no worker`);
  for (const url of render) probe.check(url.startsWith(expected), `${where}: the worker was started from ${url}, not from ${expected}`);
}

export const PAGE_ROWS = {
  "click-from-outside": {
    group: "keys-and-bridge",
    title: "a click on a control from outside the editor, pressed and released with no frame between, is announced",
    async run(probe) {
      await probe.page.evaluate(() => document.getElementById("midi-evil-heading").focus());
      const box = await probe.page.locator("#midi-evil-canvas").boundingBox();
      // The toolbar's first control, the studio's own mark, which opens the About window.
      await probe.page.evaluate(
        ([x, y]) => {
          const canvas = document.getElementById("midi-evil-canvas");
          const at = { bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, pointerType: "mouse", isPrimary: true };
          canvas.dispatchEvent(new PointerEvent("pointerdown", { ...at, button: 0, buttons: 1 }));
          canvas.dispatchEvent(new PointerEvent("pointerup", { ...at, button: 0, buttons: 0 }));
        },
        [box.x + 32, box.y + 28],
      );
      await probe.settle(200);
      const state = await probe.read();
      probe.describe("a click on the About button", state);
      probe.expectWrites(state, ["The About window is open; Tab reaches it."], "the click");
    },
  },

  "absence-walk": {
    group: "absence",
    // Five views' stops, the Mixer's and the Synth's many among them, take some 300 seconds on a
    // quiet machine.
    deadlineSeconds: 600,
    title: "a walk by Tab through every stop of the Song, Notes, Mixer, Pads and Synth views, the Automation panel, each menu and each window never reaches a removed thing",
    async run(probe) {
      const seen = [];
      await enterTheEditor(probe);
      await walk(probe, "the Song view, with the About window", seen);
      // Project › New closes the About window, which keeps the region chord to itself.
      await probe.pressUntil("Tab", "Project, button");
      await probe.press("Enter");
      await probe.pressUntil("Tab", "New, button");
      await probe.press("Enter");
      await probe.pressUntil("Alt+PageDown", "Song,");
      await probe.press("Enter");
      await probe.press("Enter", "Enter, a note");
      await walk(probe, "the Notes view, a note under the cursor", seen);
      await probe.pressUntil("Tab", "Automation, toggle button", 150);
      await probe.press("Enter", "Enter on the Notes view's Automation toggle");
      await walk(probe, "the Notes view with the Automation panel", seen);
      await probe.pressUntil("Tab", "Mixer, toggle button", 150);
      await probe.press("Enter");
      await walk(probe, "the Mixer view", seen);
      await probe.pressUntil("Tab", "Pads, toggle button", 150);
      await probe.press("Enter");
      await walk(probe, "the Pads view", seen);
      await probe.pressUntil("Tab", "Piano roll, toggle button", 150);
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Synth, toggle button", 150);
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Samples page, toggle button", 200);
      await probe.press("Enter");
      await walk(probe, "the Synth view's Samples page", seen);
      await probe.pressUntil("Tab", "Piano roll, toggle button", 150);
      await probe.press("Enter");
      for (const menu of ["Project", "+ Add track", "Track actions"]) {
        await probe.pressUntil("Tab", `${menu}, button`, 150);
        await probe.press("Enter");
        await walk(probe, `the ${menu} menu`, seen);
        await probe.press("Escape");
      }
      await probe.pressUntil("Tab", "Project, button", 150);
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Keyboard notes…");
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Sound: ", 150);
      await probe.press("Enter");
      await walk(probe, "the Keyboard notes and the Sound library windows", seen);
      for (const present of ["Synth track", "Drum track", "Track actions", "Undo", "Project", "+ Add track", "Next sound", "Keyboard notes…", "Track name", "Piano roll", "Start composing", "MIDI input port", "Refresh MIDI inputs", "Load files…", "Automation lane kind", "Automation lane, Pitch bend", "Master gain", "Output levels", "Keyboard, toggle button", "Pads, toggle button", "Synth, toggle button", "Resample section into Osc A", "Letter keys play pads"]) {
        probe.check(seen.some((text) => text.startsWith(present)), `the walk never reached ${present}, which must be there`);
      }
    },
  },

  "absence-no-way-in": {
    group: "absence",
    title: "adding and selecting a synth track in the Song and Notes views, by menu and by button, leaves the view where it was",
    async run(probe) {
      await newProjectFromTheMenu(probe);
      for (const view of ["Song,", "Piano roll"]) {
        await probe.pressUntil("Tab", "+ Add track, button", 150);
        await probe.press("Enter");
        await probe.pressUntil("Tab", "Synth track");
        const added = await probe.press("Enter");
        probe.check(added.writes.some((write) => plain(write).includes(", a synth track with the ")), `the synth track was not added: ${JSON.stringify(added.writes)}`);
        const editor = await probe.pressUntil("Alt+PageDown", view === "Song," ? "Song," : "Piano roll");
        probe.check(plain(editor.current).startsWith(view), `after adding a synth track the editor is ${editor.current}`);
        await probe.pressUntil("Alt+PageUp", "0");
        await probe.press("Enter", "Enter on the selected track");
        const after = await probe.pressUntil("Alt+PageDown", view);
        probe.check(plain(after.current).startsWith(view), `selecting the synth track changed the editor to ${after.current}`);
        if (view === "Song,") await probe.press("Enter", "Enter, into the roll");
      }
    },
  },

  "no-window-moves": {
    group: "absence",
    title: "no window moves and the side panel does not resize: no stop is named for either",
    async run(probe) {
      const seen = [];
      await enterTheEditor(probe);
      await probe.pressUntil("Tab", "Project, button");
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Keyboard notes…");
      await probe.press("Enter");
      await probe.pressUntil("Tab", "Sound: ", 150);
      await probe.press("Enter");
      await walk(probe, "three windows open", seen);
      probe.check(seen.length > 20, `the walk passed only ${seen.length} stops`);
    },
  },

  "notes-before-the-wasm": {
    group: "page",
    title: "the page's notes and desktop-only list are in the page before the wasm has started, and come before the canvas",
    opens: false,
    async run(probe) {
      // The wasm is held for the whole row, which never needs it, and the route is let go
      // however the row ends; the page closes with its request still waiting.
      const wasm = "**/evil_web_bg.wasm";
      let page;
      try {
        await probe.open(probe.settings.url, {
          waitForEditor: false,
          before: (fresh) => fresh.route(wasm, () => new Promise(() => {})),
        });
        page = await probe.page.evaluate(() => {
          const notes = document.getElementById("midi-evil-notes");
          const canvas = document.getElementById("midi-evil-canvas");
          const toggle = document.getElementById("midi-evil-notes-toggle");
          const heading = document.getElementById("midi-evil-heading");
          const before = (first, second) => Boolean(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING);
          return {
            text: notes.textContent.replace(/\s+/g, " "),
            hidden: notes.hidden,
            current: document.getElementById("midi-evil-current").textContent,
            order: before(heading, toggle) && before(toggle, notes) && before(notes, document.getElementById("midi-evil-enter-first")) && before(notes, canvas),
            expanded: toggle.getAttribute("aria-expanded"),
          };
        });
      } finally {
        await probe.page?.unrouteAll({ behavior: "ignoreErrors" });
      }
      probe.check(page.current === "Loading the editor", `the application had started: ${page.current}`);
      probe.check(page.order, "the heading, the notes' button and the notes do not come before the canvas");
      probe.check(page.hidden && page.expanded === "false", "the notes are not closed when the page loads");
      for (const chord of BROWSER_CHORDS) probe.check(page.text.includes(chord), `the notes lack ${JSON.stringify(chord)}`);
      probe.check(!page.text.includes(REFUSAL_SUFFIX), `the notes still say a chord is ${REFUSAL_SUFFIX}`);
      for (const kept of KEPT_BY_A_BROWSER) probe.check(!page.text.includes(kept), `the notes name ${kept}, which a browser keeps`);
      for (const thing of DESKTOP_ONLY) probe.check(page.text.includes(thing), `the desktop-only list lacks ${JSON.stringify(thing)}`);
      probe.check(!page.text.includes("MIDI input from a device"), "the desktop-only list still names the MIDI input, which the browser shows");
      for (const shown of NOW_SHOWN) probe.check(!page.text.includes(shown), `the desktop-only list still names ${JSON.stringify(shown)}, which the browser shows`);
      probe.check(page.text.includes("Chromium and Firefox"), "the notes do not say which browsers the page was tested in");
      probe.check(page.text.includes("a Mac’s own shortcuts are not designed yet"), "the notes do not say a Mac’s shortcuts are not designed");
      probe.check(!/\w'\w/.test(page.text), "the page's text holds a straight apostrophe, which a site's prose refuses");
    },
  },

  "page-order": {
    group: "page",
    title: "the page's order: the heading, the notes' button, the notes when open, then the editor; the notes scroll within themselves and the document never does",
    async run(probe) {
      let state = await probe.press("Tab", "Tab from the page");
      probe.check(state.activeId === "midi-evil-notes-toggle", `the first stop is ${state.activeId}, not the notes' button`);
      const button = await probe.page.locator(":focus").ariaSnapshot();
      probe.check(/button "Keyboard notes, and what is desktop-only"/.test(button), `the notes' button is ${button}`);
      state = await probe.press("Enter", "Enter on the notes' button");
      const opened = await probe.page.evaluate(() => ({
        hidden: document.getElementById("midi-evil-notes").hidden,
        expanded: document.getElementById("midi-evil-notes-toggle").getAttribute("aria-expanded"),
      }));
      probe.check(!opened.hidden && opened.expanded === "true", `the notes did not open: ${JSON.stringify(opened)}`);
      state = await probe.press("Tab", "Tab to the notes");
      probe.check(state.activeId === "midi-evil-notes", `Tab from the button reached ${state.activeId}, not the notes`);
      const region = await probe.page.locator(":focus").ariaSnapshot();
      probe.check(/region "Keyboard notes, and what is desktop-only"/.test(region), `the notes are ${region.slice(0, 80)}`);
      const scrolled = await probe.page.evaluate(() => document.getElementById("midi-evil-notes").scrollTop);
      for (let count = 0; count < 5; count += 1) await probe.press("ArrowDown", "Down in the notes");
      state = await probe.read();
      const after = await probe.page.evaluate(() => document.getElementById("midi-evil-notes").scrollTop);
      probe.check(after > scrolled, `Down did not scroll the notes: ${scrolled} then ${after}`);
      probe.check(state.scroll.every((offset) => offset === 0), `the document or the body scrolled to ${state.scroll}`);
      state = await probe.press("Tab", "Tab into the editor");
      probe.check(state.activeId === "midi-evil-canvas" && state.edge === "first", `Tab from the notes reached ${state.activeId}, edge ${state.edge}`);
      await probe.expectFocus("About MIDI Evil, button");
      state = await probe.press("Shift+Tab", "Shift+Tab at the first stop");
      if (probe.browserName === "chromium") {
        probe.check(state.activeId === "midi-evil-notes", `Shift+Tab from the editor reached ${state.activeId}, not the notes`);
      } else {
        probe.log(`    Firefox left the focus on ${state.activeTag}#${state.activeId}: the real browser's next stop is the sitting's`);
      }
    },
  },

  "layout": {
    group: "page",
    deadlineSeconds: 150,
    title: "the layout at 1366 by 768, at the page's text size and at twice it, at 683 by 384, a 1366 by 768 window at twice the zoom, at 320 by 568, a phone, and at 568 by 320, a phone on its side, the notes closed and open: the current element is two lines high, and four on the phone upright, whether its text takes one line or more, with each stop's name, role and state in sight, the transport's the widest, so the canvas keeps one height from a one-line description to the arranger's and the roll's longer ones; the current element and Leave the editor stay in the window, Leave the editor is reached by Tab, and the canvas keeps 240 pixels wherever the window has them",
    opens: false,
    async run(probe) {
      const floors = {};
      // Each window and text size, the lines the current element reserves there, and the notes'
      // states tried: two lines, and four where its section is 34em wide or less in its own text
      // and the window is 30em tall, as on a phone upright. A phone on its side keeps two, and
      // with its notes open the canvas gives up more of its floor, or Leave the editor would need
      // 352 pixels of a 320-pixel window.
      for (const [width, height, textSize, reservedLines, notesStates] of [
        [1366, 768, "100%", 2, [false, true]],
        [1366, 768, "200%", 2, [false, true]],
        [683, 384, "100%", 2, [false, true]],
        [320, 568, "100%", 4, [false, true]],
        [568, 320, "100%", 2, [false, true]],
      ]) {
        for (const notesOpen of notesStates) {
          const where = `${width} by ${height}, text at ${textSize}, notes ${notesOpen ? "open" : "closed"}`;
          await probe.open(probe.settings.url, { viewport: { width, height } });
          await probe.page.evaluate(
            ([size, open]) => {
              document.documentElement.style.fontSize = size;
              if (open) document.getElementById("midi-evil-notes-toggle").click();
            },
            [textSize, notesOpen],
          );
          // A one-line description, then the transport's, whose name is the widest, and the
          // arranger's and the roll's, which take two lines or more: the canvas above them must
          // keep one height across all four.
          await newProjectFromTheMenu(probe);
          const echoes = [];
          const short = await shortStop(probe);
          await probe.pressUntil("Tab", short);
          echoes.push(await measureTheEcho(probe, short));
          await probe.pressUntil("Alt+PageDown", "Transport,");
          echoes.push(await measureTheEcho(probe, "the transport"));
          await probe.pressUntil("Alt+PageDown", "Song,");
          echoes.push(await measureTheEcho(probe, "the arranger"));
          const roll = await probe.press("Enter", "Enter, into the roll");
          probe.check(plain(roll.current).startsWith("Piano roll, empty"), `${where}: Enter in the arranger did not open the roll: ${roll.current.slice(0, 80)}`);
          echoes.push(await measureTheEcho(probe, "the roll"));
          for (const echo of echoes) probe.log(`    ${where}, ${echo.at}: ${JSON.stringify(echo)}`);
          probe.check(echoes[0].textLines === 1, `${where}: the description at ${short} takes ${echoes[0].textLines} lines, not one, so the row cannot show the canvas holding its height`);
          probe.check(echoes.slice(1).some((echo) => echo.textLines >= 2), `${where}: none of the transport's, the arranger's and the roll's descriptions takes two lines, so the row cannot show the canvas holding its height`);
          for (const echo of echoes) {
            probe.check(Math.abs(echo.currentLines - reservedLines) < 0.01, `${where}, ${echo.at}: the current element is ${echo.currentLines} lines high, not ${reservedLines}, for a description that takes ${echo.textLines}`);
            probe.check(echo.firstSentenceLines <= Math.round(echo.currentLines), `${where}, ${echo.at}: its name, role and state take ${echo.firstSentenceLines} lines, past the ${Math.round(echo.currentLines)} the current element shows`);
            probe.check(echo.canvas === echoes[0].canvas, `${where}: the canvas is ${echoes[0].canvas} pixels high at ${echoes[0].at} and ${echo.canvas} at ${echo.at}, whose description takes ${echo.textLines} lines`);
          }
          let state = probe.last;
          for (let count = 0; count < 160 && state.activeId !== "midi-evil-leave"; count += 1) {
            state = await probe.press("Tab", "Tab", 20);
          }
          const layout = await probe.page.evaluate(() => {
            const rect = (id) => document.getElementById(id).getBoundingClientRect();
            return {
              canvas: rect("midi-evil-canvas").height,
              currentBottom: rect("midi-evil-current").bottom,
              leaveTop: rect("midi-evil-leave").top,
              leaveBottom: rect("midi-evil-leave").bottom,
              height: window.innerHeight,
              scroll: window.midiEvilGate.pageScroll(),
              notes: rect("midi-evil-notes").height,
              floor: getComputedStyle(document.getElementById("midi-evil-canvas")).minHeight,
            };
          });
          probe.log(`    ${where}: ${JSON.stringify(layout)}`);
          probe.check(state.activeId === "midi-evil-leave", `${where}: Tab from the roll never reached Leave the editor`);
          probe.check(layout.canvas === echoes[0].canvas, `${where}: the canvas is ${layout.canvas} pixels high beside the focused Leave the editor and ${echoes[0].canvas} at ${echoes[0].at}`);
          probe.check(layout.currentBottom <= layout.height, `${where}: the current element ends at ${layout.currentBottom} of a ${layout.height}-pixel window`);
          probe.check(layout.leaveTop >= 0 && layout.leaveBottom <= layout.height, `${where}: Leave the editor spans ${layout.leaveTop} to ${layout.leaveBottom} of a ${layout.height}-pixel window`);
          probe.check(layout.scroll.every((offset) => offset === 0), `${where}: the document or the body scrolled to ${layout.scroll}`);
          probe.check(!notesOpen || layout.notes > 0, `${where}: the open notes have no height`);
          probe.check(layout.canvas > 0, `${where}: the canvas has no height`);
          // A window of 768 pixels has room for the floor; a short one gives the floor up
          // before it loses a control.
          if (height >= 768) probe.check(layout.canvas >= 240, `${where}: the canvas is ${layout.canvas} pixels high, under its 240`);
          // The floor is in pixels, not in text: one that grew with the text would take the
          // room the notes and Leave the editor need at twice the size.
          floors[textSize] ??= layout.floor;
          probe.check(layout.floor === floors["100%"] || width !== 1366, `${where}: the canvas's least height is ${layout.floor} at this text size and ${floors["100%"]} at the page's`);
        }
      }
    },
  },

  "full-description": {
    group: "page",
    deadlineSeconds: 240,
    title: "Full description, beside Leave the editor: opened, the whole of the current element can be read by sight at every size, by Page Down with the focus still in the editor, a text field included; the canvas keeps one height as the focus moves, both buttons stay in the window, and closed again the page is as it was",
    opens: false,
    async run(probe) {
      const measure = () => probe.page.evaluate(() => {
        const rect = (id) => document.getElementById(id).getBoundingClientRect();
        const current = document.getElementById("midi-evil-current");
        return {
          canvas: rect("midi-evil-canvas").height,
          shown: current.clientHeight,
          whole: current.scrollHeight,
          top: current.scrollTop,
          line: parseFloat(getComputedStyle(current).lineHeight),
          sideways: current.scrollWidth > current.clientWidth,
          currentBottom: rect("midi-evil-current").bottom,
          leaveTop: rect("midi-evil-leave").top,
          buttonsBottom: Math.max(rect("midi-evil-leave").bottom, rect("midi-evil-whole-toggle").bottom),
          height: window.innerHeight,
          scroll: window.midiEvilGate.pageScroll(),
        };
      });
      for (const [width, height, textSize, notesOpen] of [
        [1366, 768, "100%", false],
        [1280, 720, "100%", false],
        [1280, 720, "100%", true],
        [900, 600, "100%", false],
        [640, 360, "100%", false],
        [640, 360, "100%", true],
        [320, 568, "100%", false],
        [320, 568, "125%", true],
        [320, 568, "200%", false],
        [568, 320, "100%", false],
        [568, 320, "100%", true],
      ]) {
        const where = `${width} by ${height}, text at ${textSize}, notes ${notesOpen ? "open" : "closed"}`;
        await probe.open(probe.settings.url, { viewport: { width, height } });
        await probe.page.evaluate(
          ([size, open]) => {
            document.documentElement.style.fontSize = size;
            if (open) document.getElementById("midi-evil-notes-toggle").click();
          },
          [textSize, notesOpen],
        );
        await newProjectFromTheMenu(probe);
        const closed = await measure();
        await probe.page.evaluate(() => document.getElementById("midi-evil-leave").focus());
        let state = await probe.press("Tab", "Tab from Leave the editor");
        probe.check(state.activeId === "midi-evil-whole-toggle", `${where}: Tab from Leave the editor reached ${state.activeId}, not Full description`);
        const named = await probe.page.locator(":focus").ariaSnapshot();
        probe.check(/button "Full description"/.test(named), `${where}: the button is ${named}`);
        await probe.press("Enter", "Enter on Full description");
        const expanded = () => probe.page.evaluate(() => document.getElementById("midi-evil-whole-toggle").getAttribute("aria-expanded"));
        probe.check((await expanded()) === "true", `${where}: the button does not say it is expanded`);
        // Opened, the element is a stop between the editor and Leave the editor, both ways.
        await probe.press("Shift+Tab", "Shift+Tab to Leave the editor");
        state = await probe.press("Shift+Tab", "Shift+Tab to the open description");
        probe.check(state.activeId === "midi-evil-current", `${where}: Shift+Tab from Leave the editor reached ${state.activeId}, not the open description`);
        state = await probe.press("Shift+Tab", "Shift+Tab into the editor");
        probe.check(state.activeId === "midi-evil-canvas" && state.edge !== "first", `${where}: Shift+Tab from the open description reached ${state.activeId}, edge ${state.edge}, not the editor's last stop`);
        const heights = [];
        for (const [chord, stop, element] of [
          ["Tab", await shortStop(probe), "midi-evil-canvas"],
          ["Tab", "Project name", "midi-evil-text-entry"],
          ["Alt+PageDown", "Transport,", "midi-evil-canvas"],
          ["Alt+PageDown", "Song,", "midi-evil-canvas"],
        ]) {
          // The song's name is in the bars of a wide window, and else in the More panel, which two
          // Escapes leave: the field's own, and the panel's.
          const inMore = stop === "Project name" && width < 1120;
          if (inMore) {
            await probe.pressUntil("Tab", "More, toggle button");
            await probe.press("Enter", "Enter on More");
          }
          state = await probe.pressUntil(chord, stop);
          let now = await measure();
          heights.push(now.canvas);
          probe.check(now.top === 0, `${where}, ${stop}: the description opens at ${now.top}, not at its beginning`);
          probe.check(!now.sideways, `${where}, ${stop}: the description scrolls sideways`);
          probe.check(now.shown >= 2 * now.line - 1, `${where}, ${stop}: the open description shows ${now.shown} pixels, under two of its lines`);
          let read = now.top + now.shown;
          for (let count = 0; count < 120 && read < now.whole - 1; count += 1) {
            state = await probe.press("PageDown", "Page Down", 20);
            now = await measure();
            probe.check(now.top <= read, `${where}, ${stop}: Page Down passed text by, from ${read} to ${now.top}`);
            if (now.top + now.shown <= read) break;
            read = now.top + now.shown;
          }
          probe.check(read >= now.whole - 1, `${where}, ${stop}: Page Down shows ${read} of the description's ${now.whole} pixels`);
          probe.check(state.activeId === element && plain(state.current).startsWith(stop), `${where}, ${stop}: after Page Down the focus is on ${state.activeId}, which says ${state.current.slice(0, 60)}`);
          for (let count = 0; count < 120 && now.top > 0; count += 1) {
            await probe.press("PageUp", "Page Up", 20);
            now = await measure();
          }
          probe.check(now.top === 0, `${where}, ${stop}: Page Up did not come back to the beginning`);
          if (inMore) {
            await probe.press("Escape", "Escape from the field");
            await probe.press("Escape", "Escape from the More panel");
          }
        }
        // A name can be long and have no spaces, and no key scrolls the description sideways.
        const sideways = await probe.page.evaluate(() => {
          const current = document.getElementById("midi-evil-current");
          const says = current.textContent;
          current.textContent = "x".repeat(400);
          const wide = current.scrollWidth > current.clientWidth;
          current.textContent = says;
          return wide;
        });
        probe.check(!sideways, `${where}: a long name with no spaces runs out of the description sideways`);
        const open = await measure();
        probe.log(`    ${where}: closed ${JSON.stringify(closed)}, open ${JSON.stringify(open)}`);
        probe.check(heights.every((one) => one === heights[0]), `${where}: with the description open the canvas was ${heights.join(", ")} pixels high`);
        probe.check(open.canvas > 0, `${where}: the canvas has no height`);
        // Lower, the editor would take a phone's form when the description opens.
        if (closed.canvas >= 432) probe.check(open.canvas >= 432, `${where}: the open description leaves the canvas ${open.canvas} pixels, under a phone's 432`);
        // On its side a phone's editor keeps its bar and as much again under it.
        if (height <= 480 && !notesOpen) probe.check(open.canvas >= 140, `${where}: the open description leaves the canvas ${open.canvas} pixels`);
        probe.check(open.currentBottom <= open.leaveTop && open.buttonsBottom <= open.height, `${where}: the description ends at ${open.currentBottom} and the buttons at ${open.buttonsBottom} of a ${open.height}-pixel window`);
        // A phone upright at twice the text holds the page only once the description is open:
        // closed, the canvas's floor puts the buttons below the window, and focusing one scrolls.
        if (closed.buttonsBottom <= closed.height) probe.check(open.scroll.every((offset) => offset === 0), `${where}: the document or the body scrolled to ${open.scroll}`);
        await probe.page.evaluate(() => document.getElementById("midi-evil-whole-toggle").click());
        const again = await measure();
        probe.check((await expanded()) === "false" && again.canvas === closed.canvas && again.shown === closed.shown, `${where}: closed again the canvas is ${again.canvas} and the element ${again.shown} pixels high, not ${closed.canvas} and ${closed.shown}`);
        const stop = await probe.page.evaluate(() => document.getElementById("midi-evil-current").hasAttribute("tabindex"));
        probe.check(!stop, `${where}: the closed element is still a stop`);
      }
    },
  },

  "bundle-base-from-the-meta": {
    group: "page",
    deadlineSeconds: 150,
    title: "the bundle's address from the page's midi-evil-bundle meta: none and an empty one start the worker beside the page; one naming the bundle from a page elsewhere starts it there; one without its slash fails the start, in words, once",
    opens: false,
    async run(probe) {
      const bundle = new URL("./", probe.settings.url).href;
      for (const [where, meta] of [["no meta", ""], ["an empty meta", '<meta name="midi-evil-bundle" content="">']]) {
        const workers = [];
        await probe.open(probe.settings.url, {
          before: async (page) => {
            page.on("worker", (worker) => workers.push(worker.url()));
            await servedWith(probe, probe.settings.url, meta)(page);
          },
        });
        await playedWithWorkersFrom(probe, workers, bundle, where);
      }
      // A page in a directory of its own, naming the bundle's, beside which nothing is served.
      const bundlePath = new URL(bundle).pathname;
      const elsewhere = new URL("../elsewhere/index.html", bundle).href;
      const workers = [];
      await probe.open(elsewhere, {
        before: async (page) => {
          page.on("worker", (worker) => workers.push(worker.url()));
          await servedWith(probe, elsewhere, `<meta name="midi-evil-bundle" content="${bundlePath}">`, `${bundlePath}evil_web.js`)(page);
        },
      });
      await playedWithWorkersFrom(probe, workers, bundle, "a page elsewhere naming the bundle");
      // The bundle named without its slash.
      const unslashed = bundlePath.replace(/\/$/, "");
      await probe.open(probe.settings.url, {
        waitForEditor: false,
        before: async (page) => {
          // The description opened whole before the start fails, which has to close it.
          await page.addInitScript(() => {
            document.addEventListener("readystatechange", () => {
              if (document.readyState !== "interactive") return;
              document.getElementById("midi-evil-whole-toggle").click();
              window.midiEvilGateOpened = document.getElementById("midi-evil-current").tabIndex === 0;
            });
          });
          await servedWith(probe, probe.settings.url, `<meta name="midi-evil-bundle" content="${unslashed}">`)(page);
        },
      });
      await probe.page.waitForFunction(() => document.getElementById("midi-evil-canvas").dataset.start !== "loading", null, { timeout: 60000 });
      await probe.settle(200);
      const failed = await probe.read();
      const sentence = `MIDI Evil did not start: the bundle address the page names, ${unslashed}, does not end in a slash`;
      probe.check(failed.current === sentence, `the bundle named without its slash: the current element says ${JSON.stringify(failed.current)}`);
      probe.expectWrites(failed, [sentence], "the bundle named without its slash");
      const shown = await probe.page.evaluate(() =>
        ["midi-evil-canvas", "midi-evil-enter-first", "midi-evil-enter-last", "midi-evil-leave", "midi-evil-whole-toggle"].filter((id) => !document.getElementById(id).hidden),
      );
      probe.check(shown.length === 0, `the bundle named without its slash: ${shown.join(", ")} still shown`);
      probe.check(await probe.page.evaluate(() => document.getElementById("midi-evil-canvas").dataset.start) === "failed", "the bundle named without its slash: the start is not failed");
      const description = await probe.page.evaluate(() => ({
        opened: window.midiEvilGateOpened,
        stop: document.getElementById("midi-evil-current").hasAttribute("tabindex"),
        whole: document.getElementById("midi-evil-current-section").hasAttribute("data-whole"),
      }));
      probe.check(description.opened && !description.stop && !description.whole, `the bundle named without its slash: the description, opened before the start failed, is ${JSON.stringify(description)}`);
      // The failure reaches the console as well, as every failure to start does; it is this row's.
      const logged = probe.errors.filter((error) => error.includes(sentence));
      probe.check(logged.length === 1, `the bundle named without its slash: the console logged the failure ${logged.length} times, not once`);
      probe.errors = probe.errors.filter((error) => !error.includes(sentence));
    },
  },

  "visitor-ignores-the-gate": {
    group: "page",
    title: "the visitor's bundle ignores ?fixture=, ?shows= and the gate's way of giving the application its files, and only the gate's wasm carries the gate's marker",
    opens: false,
    async run(probe) {
      await probe.open(`${probe.settings.url}?fixture=twins&shows=desktop&give=large-kit`);
      const canvasMarked = await probe.page.evaluate(() => document.getElementById("midi-evil-canvas").dataset.gateBundle ?? "");
      probe.check(canvasMarked === "", `the visitor's canvas carries ${canvasMarked}`);
      const given = await probe.page.evaluate(() => document.getElementById("midi-evil-canvas").dataset.gateGivenBytes ?? "");
      probe.check(given === "", `?give=large-kit gave the visitor's application ${given} bytes`);
      await enterTheEditor(probe);
      const seen = [];
      for (let count = 0; count < 12; count += 1) {
        const state = await probe.press("Tab");
        seen.push(plain(state.current));
        const found = leftOutIn(state.current);
        if (found) probe.fail(`?shows=desktop drew ${found} in the visitor's bundle`);
      }
      const named = await probe.pressUntil("Tab", "Project name");
      probe.check(plain(named.current).endsWith("text field, Untitled"), `?fixture=twins opened a project in the visitor's bundle: ${named.current}`);
      const marker = probe.settings.marker;
      probe.check(Boolean(marker), "the probe was given no marker");
      const carried = await probe.page.evaluate(
        async ([visitor, gate, text]) => {
          const holds = async (url) => {
            const bytes = new Uint8Array(await (await fetch(url)).arrayBuffer());
            const wanted = new TextEncoder().encode(text);
            outer: for (let index = 0; index + wanted.length <= bytes.length; index += 1) {
              for (let offset = 0; offset < wanted.length; offset += 1) {
                if (bytes[index + offset] !== wanted[offset]) continue outer;
              }
              return true;
            }
            return false;
          };
          return { visitor: await holds(visitor), gate: await holds(gate) };
        },
        [new URL("evil_web_bg.wasm", probe.settings.url).href, new URL("evil_web_bg.wasm", probe.settings.gateUrl).href, marker],
      );
      probe.check(carried.gate, "the gate's wasm does not carry the marker");
      probe.check(!carried.visitor, "the visitor's wasm carries the gate's marker");
    },
  },
};
