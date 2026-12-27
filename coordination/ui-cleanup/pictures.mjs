// Photographs every view of a running MIDI Evil page at every size the UI cleanup is judged by.
//
//   node pictures.mjs <page address> <song.evil> <output directory> [WIDTHxHEIGHT ...]
//
// It opens the song as a visitor does, through Open project and the page's file chooser, then
// walks to each view's button by Tab and reads the page's own current element to know it is there,
// so it needs no coordinates and goes on working as the layout changes. A size narrower than 600
// or shorter than 500 is opened as a touch screen. VIEWS names some of the views,
// comma-separated; HOLD is a key to hold for a second picture of each;
// PANELS=yes adds a picture with each of the two side panels open, where the size has them;
// ENTER is a comma-separated list of what to press Enter on, each by how its name begins, with a
// picture after each;
// PLAYWRIGHT_FROM is a package.json whose node_modules holds Playwright.
// TOUCH=yes opens every size as a touch screen.
// It judges nothing: a person or a reviewer looks at what it writes.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { join } from "node:path";

const [address, song, output, ...sizes] = process.argv.slice(2);
if (!output) throw new Error("usage: pictures.mjs <page address> <song.evil> <output directory> [WIDTHxHEIGHT ...]");
const { chromium } = createRequire(process.env.PLAYWRIGHT_FROM ?? import.meta.url)("playwright");
const VIEWS = {
  song: /^song\b/i,
  notes: /^(piano roll|notes)\b/i,
  mixer: /^mixer\b(?! &)/i,
  synth: /^synth\b/i,
  keyboard: /^keyboard\b/i,
  pads: /^pads\b/i,
};
const wanted = process.env.VIEWS?.split(",") ?? Object.keys(VIEWS);
const MOST_STEPS = 160;

mkdirSync(output, { recursive: true });
const browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
for (const size of sizes.length ? sizes : ["1440x900", "1280x720", "820x1180", "390x664"]) {
  const [width, height] = size.split("x").map(Number);
  const touch = process.env.TOUCH === "yes" || width < 900 || height < 500;
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch });
  const page = await context.newPage();
  page.on("pageerror", (error) => console.error(`${size}: the page raised ${error.message}`));
  await page.goto(address);
  await page.waitForFunction(() => document.getElementById("midi-evil-canvas")?.dataset.start === "started", null, { timeout: 240_000 });
  const current = () => page.evaluate(() => document.getElementById("midi-evil-current").textContent.replaceAll("\u00a0", " ").trim());
  const press = async (key) => {
    await page.keyboard.press(key);
    await page.waitForTimeout(60);
    return current();
  };
  const walkTo = async (name, step = "Tab") => {
    for (let taken = 0; taken < MOST_STEPS; taken += 1) if (name.test(await press(step))) return true;
    return false;
  };
  const shoot = (name) => page.screenshot({ path: join(output, `${size}-${name}.png`) });
  await page.waitForTimeout(500);
  await shoot("welcome");
  await page.evaluate(() => document.getElementById("midi-evil-canvas").focus());
  if (!(await walkTo(/^Open project/))) throw new Error(`${size}: no Open project button was reached`);
  const chooser = page.waitForEvent("filechooser");
  await page.keyboard.press("Enter");
  await (await chooser).setFiles(song);
  await page.waitForTimeout(1500);
  for (const view of wanted) {
    await page.evaluate(() => document.getElementById("midi-evil-canvas").focus());
    const isButton = new RegExp(`${VIEWS[view].source}.*\\bbutton`, "i");
    // A phone lists the views it has no button for.
    if (width < 600 || height < 595) {
      const list = height < 595 && width >= 520 ? /^View\b.*\bbutton/ : /^Workstation\b.*\bbutton/;
      if (list.source.includes("View") || !["keyboard", "pads"].includes(view)) {
        await walkTo(list);
        await press("Enter");
      }
    }
    if (!(await walkTo(isButton))) {
      console.error(`${size}: ${view} was not reached; the last stop says ${await current()}`);
      continue;
    }
    await press("Enter");
    await page.waitForTimeout(900);
    await shoot(view);
    if (process.env.HOLD) {
      await page.keyboard.down(process.env.HOLD);
      await page.waitForTimeout(400);
      await shoot(`${view}-held`);
      await page.keyboard.up(process.env.HOLD);
    }
    for (const panel of process.env.PANELS ? ["Track", "More"] : []) {
      if (!(await walkTo(new RegExp(`^${panel}\\b.*\\bbutton`)))) continue;
      await press("Enter");
      await page.waitForTimeout(600);
      await shoot(`${view}-${panel.toLowerCase()}`);
      await press("Escape");
    }
    for (const name of process.env.ENTER?.split(",") ?? []) {
      if (!(await walkTo(new RegExp(`^${name}`)))) continue;
      await press("Enter");
      await page.waitForTimeout(600);
      await shoot(`${view}-${name.toLowerCase().replaceAll(" ", "-")}`);
    }
    console.log(`${size} ${view}`);
  }
  await context.close();
}
await browser.close();
