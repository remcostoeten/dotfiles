import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [url, selector, out = "./shots"] = process.argv.slice(2);
if (!url || !selector) {
  console.error("usage: node hover-shots.mjs URL SURFACE_SELECTOR [OUT_DIR]");
  process.exit(2);
}
const inkSelector = process.env.INK ?? ".kk-ink, .ink";
const width = Number(process.env.WIDTH ?? 1440);

async function loadChromium() {
  const target = process.env.PLAYWRIGHT_CORE;
  if (target) return (await import(pathToFileURL(join(target, "index.mjs")).href)).chromium;
  const require = createRequire(join(process.cwd(), "noop.js"));
  return (await import(pathToFileURL(require.resolve("playwright-core")).href)).chromium;
}

function countInk([root, ink]) {
  const clones = [...document.querySelector(root).querySelectorAll(ink)];
  const visible = clones.filter((clone) => getComputedStyle(clone).visibility === "visible");
  return { clones: clones.length, visible: visible.length };
}

async function sweep(page, box, from, to, steps, pause) {
  for (let index = 0; index <= steps; index += 1) {
    const t = index / steps;
    await page.mouse.move(box.x + box.width * (from[0] + (to[0] - from[0]) * t), box.y + box.height * (from[1] + (to[1] - from[1]) * t));
    await page.waitForTimeout(pause);
  }
}

const chromium = await loadChromium();
const browser = await chromium.launch({
  executablePath: process.env.CHROME ?? "/usr/bin/google-chrome-stable",
  headless: true,
});
mkdirSync(out, { recursive: true });
const errors = [];
const page = await browser.newPage({ viewport: { width, height: 900 }, deviceScaleFactor: 2 });
page.on("pageerror", (error) => errors.push(error.message));
page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
await page.goto(url, { waitUntil: "networkidle" });
const surface = page.locator(selector).first();
await surface.evaluate((node) => node.scrollIntoView({ block: "center" }));
await page.waitForTimeout(3200);
const box = await surface.boundingBox();
if (!box) throw new Error(`no box for ${selector}`);
await page.mouse.move(box.x - 40, box.y + box.height / 2);
await sweep(page, box, [0.2, 0.5], [0.45, 0.4], 12, 40);
await surface.screenshot({ path: join(out, "hover-enter.png") });
await sweep(page, box, [0.45, 0.4], [0.75, 0.62], 16, 40);
await surface.screenshot({ path: join(out, "hover-mid.png") });
await page.waitForTimeout(1000);
await surface.screenshot({ path: join(out, "hover-settle.png") });
const during = await page.evaluate(countInk, [selector, inkSelector]);
await page.mouse.move(box.x + box.width + 60, box.y + box.height / 2, { steps: 6 });
await page.waitForTimeout(350);
await surface.screenshot({ path: join(out, "leave-mid.png") });
await page.waitForTimeout(1200);
await surface.screenshot({ path: join(out, "leave-done.png") });
const after = await page.evaluate(countInk, [selector, inkSelector]);
await browser.close();
console.log(`ink clones: ${during.clones}, visible while hovered: ${during.visible}, visible after leave: ${after.visible}`);
console.log(errors.length ? errors.join("\n") : "no console errors");
console.log(`screenshots in ${out}`);
