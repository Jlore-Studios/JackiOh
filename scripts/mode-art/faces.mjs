// Photographs the card faces and the card back the scenes stage, from a running client (`README.md` here).
//
//   node scripts/mode-art/faces.mjs "vainglorious-069|Yates" "core-100|Ceaseless Void"
//
// Each face is found in the Card Almanac by its name and saved as faces/<id>.png; the back comes from a hotseat's hand.

import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const { chromium } = createRequire(import.meta.url)("playwright");
const CLIENT = process.env.CLIENT ?? "http://localhost:5173";
const OUT = join(dirname(fileURLToPath(import.meta.url)), "faces");

mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch();

const almanac = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 6, reducedMotion: "reduce" });
await almanac.goto(`${CLIENT}/almanac`);
for (const card of process.argv.slice(2)) {
  const [id, name] = card.split("|");
  await almanac.fill('[data-testid="db-search"]', name);
  const face = almanac.locator(`[data-testid="card-pool-${id}"] .cf`).first();
  await face.waitFor();
  await face.screenshot({ path: join(OUT, `${id}.png`) });
}

const hotseat = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 10, reducedMotion: "reduce" });
await hotseat.goto(`${CLIENT}/dev/hotseat?seed=42`);
await hotseat.locator(".card-back").first().screenshot({ path: join(OUT, "back.png"), animations: "disabled" });
await browser.close();
