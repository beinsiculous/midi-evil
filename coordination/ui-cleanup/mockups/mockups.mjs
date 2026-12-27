// Draws the plan's mockups: node mockups.mjs <output directory> [WIDTHxHEIGHT ...]
// PLAYWRIGHT_FROM is a package.json whose node_modules holds Playwright. The notes are the tracked
// Bach invention's own. Each line printed gives the bars' height, what the view measured of
// itself, and anything that did not fit.
import { createRequire } from "node:module";
import { mkdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const [output, ...sizes] = process.argv.slice(2);
const { chromium } = createRequire(process.env.PLAYWRIGHT_FROM ?? import.meta.url)("playwright");
const song = JSON.parse(readFileSync(join(here, "../../web/probes/fixtures/bach.evil"), "utf8"));
const notes = song.tracks.map((track) => track.notes.map((note) => [note.start_tick, note.pitch, note.duration_ticks]));
const markup = readFileSync(join(here, "mockup.html"), "utf8").replace("/*NOTES*/[[],[]]", JSON.stringify(notes));
mkdirSync(output, { recursive: true });
const browser = await chromium.launch();
for (const size of sizes.length ? sizes : ["1440x900", "1280x720", "820x1180", "390x664", "664x390", "320x568", "568x320"]) {
  const [width, height] = size.split("x").map(Number);
  const page = await (await browser.newContext({ viewport: { width, height } })).newPage();
  await page.route("http://mockup/**", (route) => route.fulfill({ contentType: "text/html", body: markup }));
  for (const view of ["song", "notes", "mixer", "synth", "keyboard", "pads"]) {
    await page.goto(`http://mockup/?view=${view}`);
    const { bars, said, over } = await page.evaluate(() => ({ ...document.body.dataset }));
    console.log(`${size} ${view}: bars ${bars}; ${said || "-"}${over ? `; DOES NOT FIT ${over}` : ""}`);
    await page.screenshot({ path: join(output, `${size}-${view}.png`) });
  }
}
await browser.close();
