import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [url, selector, out = "./shots", ...rest] = process.argv.slice(2);
if (!url || !selector) {
  console.error("usage: node freeze-shots.mjs URL SELECTOR [OUT_DIR] [MS ...]");
  process.exit(2);
}
const times = rest.length ? rest.map(Number) : [0, 1000, 2000, 3000];
const widths = (process.env.WIDTHS ?? "1440,390").split(",").map(Number);
const skip = (process.env.SKIP ?? "draw,fade").split(",");

async function loadChromium() {
  const target = process.env.PLAYWRIGHT_CORE;
  if (target) return (await import(pathToFileURL(join(target, "index.mjs")).href)).chromium;
  const require = createRequire(join(process.cwd(), "noop.js"));
  return (await import(pathToFileURL(require.resolve("playwright-core")).href)).chromium;
}

function freeze([root, ms, names]) {
  for (const animation of document.querySelector(root).getAnimations({ subtree: true })) {
    const name = animation.animationName ?? "";
    if (names.some((part) => name === part || name.endsWith(`-${part}`))) continue;
    animation.pause();
    animation.currentTime = ms + (animation.effect?.getTiming().delay ?? 0);
  }
}

const chromium = await loadChromium();
const browser = await chromium.launch({
  executablePath: process.env.CHROME ?? "/usr/bin/google-chrome-stable",
  headless: true,
});
mkdirSync(out, { recursive: true });
const errors = [];
for (const width of widths) {
  const page = await browser.newPage({ viewport: { width, height: 900 }, deviceScaleFactor: 2 });
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto(url, { waitUntil: "networkidle" });
  const grid = page.locator(selector).first();
  await grid.evaluate((node) => node.scrollIntoView({ block: "center" }));
  await page.waitForTimeout(400);
  await grid.screenshot({ path: join(out, `${width}-draw.png`) });
  await page.waitForTimeout(2800);
  for (const ms of times) {
    await page.evaluate(freeze, [selector, ms, skip]);
    await page.waitForTimeout(60);
    await grid.screenshot({ path: join(out, `${width}-${ms}.png`) });
  }
  await page.close();
}
await browser.close();
console.log(errors.length ? errors.join("\n") : "no console errors");
console.log(`screenshots in ${out}`);
