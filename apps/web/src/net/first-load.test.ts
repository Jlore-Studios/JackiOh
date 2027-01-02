// #3499: the first load downloads no patch history (only `patches/source.ts`'s lazy glob loads
// `patches.json`) and fits a gzip budget.

import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { basename, dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { shellTestid } from "../auth/testids.ts";
import { soundTablesNow } from "../audio/soundTablesLoader.ts";
import { flavourNow } from "../cards/flavour.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { BUILT, NO_BUILD } from "../test/builtClient.ts";
import { COSMETIC_NAMES } from "../wire/generated/cosmeticNames.ts";
import { COSMETIC_OFFERS } from "../wire/generated/cosmeticOffers.ts";
import "../audio/engine.ts";
import "../routes/landing.tsx";

const WEB = join(dirname(fileURLToPath(import.meta.url)), "../..");
const SRC = join(WEB, "src");
const PATCHES = join(WEB, "../../crates/cards/patches/patches.json");
const SOURCE = join(SRC, "patches/source.ts");

/**
 * Gzipped bytes the entry chunk and its preloads may take (#3499): a backstop ~2% over the last
 * measurement (`vite build --mode development`, as CI builds it); the exact guards are the content
 * tests below. Putting `patches.json` back would add ~107.5 KB gzipped. A change that crosses it
 * raises it on purpose, with its measurement in the commit or pull request. Raised by #3394, #3596,
 * #4039, #6984 (the preference stores' refused-write notice, ~1.1 KB gzipped across the entry's
 * chunks: 377,449 bytes measured, `main` fit 376,832) and #7863 (the Automated badge, Report bot and
 * the bot opt-in on screens the entry draws: 385,243 bytes measured in CI) and #9324 (sign-in on Amplify beside
 * Supabase's, both needed until Supabase's goes: 332,560 bytes measured, `main` 329,647); lowered by #4130, #4180, #4222,
 * #4435, #4428, #4444, #4517, #4714 and #8811 (the animation planner, the move rules and the Dev tools:
 * 368,048 bytes measured, down from 386,130) and #9059 (the inbox's panel and the match result it brought:
 * 366,307 bytes measured, down from 372,917) and #9112 (the painters of three card sets and the Starships:
 * 323,399 bytes measured, down from 366,454) and #3499 again (the Mythics' dioramas, once CI ran this file on a build
 * again: 324,706 bytes measured, down from 336,564), each of which would cross it again if its moved data came back.
 * #9962 moved the showcase's stats out as well: 321,625 bytes measured with it.
 */
const FIRST_LOAD_GZIP_BUDGET_BYTES = 331_776; // 81 × 4096

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "test" || name === "pkg" ? [] : sources(path);
    return /\.(ts|tsx)$/u.test(name) && !/\.test\.tsx?$/u.test(name) ? [path] : [];
  });
}

it("#3499 no non-test module imports patches.json statically", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticImport = /from\s+["'][^"']*patches\/patches\.json["']/u;
  const dynamicImport = /import\(\s*["'][^"']*patches\/patches\.json["']\s*\)/u;
  const offenders = files.filter((path) => {
    const text = readFileSync(path, "utf8");
    return staticImport.test(text) || dynamicImport.test(text);
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
  expect(readFileSync(SOURCE, "utf8")).toContain("import.meta.glob");
});

it("#4180 no non-test module imports catalog.json statically or dynamically", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticImport = /from\s+["'][^"']*catalog\.json["']/u;
  const dynamicImport = /import\(\s*["'][^"']*catalog\.json["']\s*\)/u;
  const offenders = files.filter((path) => {
    // The `@jackioh/cards` surface: the lazy chunks' shared catalog, never the entry's.
    if (relative(SRC, path) === "wire/cards.ts") return false;
    const text = readFileSync(path, "utf8");
    return staticImport.test(text) || dynamicImport.test(text);
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
});

it("#4180 only cards/chinese.ts names the Chinese sidecars, through a lazy glob", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const sidecar = /chinese(-terms)?\.json/u;
  const namers = files.filter((path) => sidecar.test(readFileSync(path, "utf8")));
  expect(namers.map((path) => relative(SRC, path))).toEqual(["cards/chinese.ts"]);
  const loader = readFileSync(join(SRC, "cards/chinese.ts"), "utf8");
  expect(loader).toContain("import.meta.glob");
  expect(loader).not.toMatch(/from\s+["'][^"']*chinese(-terms)?\.json["']/u);
  expect(loader).not.toMatch(/import\(\s*["'][^"']*chinese(-terms)?\.json["']\s*\)/u);
});

it("#4130 no non-test module imports sound tables or raw sound data files statically", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticDataImport = /from\s+["'][^"']*(?:voice-manifest\.json|voice-text\.json|card-audio\.json5|music-manifest\.json|music-cards\.json)["']/u;
  const rawDataImport = /["'][^"']*(?:voice-manifest\.json|voice-text\.json|card-audio\.json5|music-manifest\.json|music-cards\.json)\?raw["']/u;
  const staticTablesImport = /from\s+["'][^"']*soundTables(?:\.ts)?["']/u;
  const offenders = files.filter((path) => {
    const rel = relative(SRC, path);
    if (rel === "audio/soundTables.ts") return false;
    const text = readFileSync(path, "utf8");
    return staticDataImport.test(text) || rawDataImport.test(text) || staticTablesImport.test(text);
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
});

it("#9418 no non-test module imports json5", () => {
  // The build parses the `.json5` tables (`../../json5-tables.ts`), so no page code needs the parser.
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const importsJson5 = /["']json5["']/u;
  const offenders = files.filter((path) => importsJson5.test(readFileSync(path, "utf8")));
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
});

it("#4130 importing engine.ts and the landing does not load the sound tables", () => {
  expect(soundTablesNow()).toBeNull();
});

it("#4428 no non-test module statically imports sfx.ts", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticFrom = /from\s+["']([^"']+)["']/gu;
  const importsSfx = (specifier: string): boolean => (specifier.split("/").pop() ?? "") === "sfx.ts";
  const offenders = files.filter((path) => {
    const rel = relative(SRC, path);
    // Reached only through a dynamic import (#4428).
    if (rel === "audio/soundTables.ts") return false;
    // `import type` lines emit no bytes: only a value import joins the chunk.
    const text = readFileSync(path, "utf8")
      .split("\n")
      .filter((line) => !/^\s*import\s+type\b/.test(line))
      .join("\n");
    return [...text.matchAll(staticFrom)].some((match) => importsSfx(match[1] ?? ""));
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
  // Only their loader may import them, dynamically.
  const dynamicSfx = /import\(\s*["'][^"']*sfx\.ts["']\s*\)/u;
  const holders = files.filter((path) => dynamicSfx.test(readFileSync(path, "utf8")));
  expect(holders.map((path) => relative(SRC, path))).toEqual(["audio/sfxLoader.ts"]);
});

it("#4444 no non-test module statically imports the friends drawer panels", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticFrom = /from\s+["']([^"']+)["']/gu;
  const drawerPanel = (specifier: string): boolean =>
    ["ChallengeDialog.tsx", "ChatPanel.tsx", "FriendList.tsx", "FriendRows.tsx", "FriendMenu.tsx"].includes(specifier.split("/").pop() ?? "");
  // Already reached only through a lazy chunk.
  const allowed = new Set([
    "together/FriendsDrawer.tsx",
    "together/TogetherRoute.tsx",
    "together/TogetherPanels.tsx",
    "together/FriendList.tsx",
    "together/FriendRows.tsx",
  ]);
  const offenders = files.filter((path) => {
    const rel = relative(SRC, path);
    if (allowed.has(rel)) return false;
    // `import type` lines emit no bytes: only a value import joins the chunk.
    const text = readFileSync(path, "utf8")
      .split("\n")
      .filter((line) => !/^\s*import\s+type\b/.test(line))
      .join("\n");
    return [...text.matchAll(staticFrom)].some((match) => drawerPanel(match[1] ?? ""));
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
  // Only its chunk may import it, dynamically.
  const dynamicDrawer = /import\(\s*["'][^"']*FriendsDrawer\.tsx["']\s*\)/u;
  const holders = files.filter((path) => dynamicDrawer.test(readFileSync(path, "utf8")));
  expect(holders.map((path) => relative(SRC, path))).toEqual(["together/friendsDrawerChunk.ts"]);
});

it("#9059 only inboxPanelChunk.ts imports the inbox panel, dynamically", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticFrom = /from\s+["']([^"']+)["']/gu;
  const offenders = files.filter((path) => {
    // `import type` lines emit no bytes: only a value import joins the chunk.
    const text = readFileSync(path, "utf8")
      .split("\n")
      .filter((line) => !/^\s*import\s+type\b/u.test(line))
      .join("\n");
    return [...text.matchAll(staticFrom)].some((match) => (match[1] ?? "").split("/").pop() === "InboxPanel.tsx");
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
  // An `import("./InboxPanel.tsx").InboxPanelProps` type would count too: the chunk is the only holder.
  const dynamicPanel = /import\(\s*["'][^"']*\/InboxPanel\.tsx["']\s*\)/u;
  const holders = files.filter((path) => dynamicPanel.test(readFileSync(path, "utf8")));
  expect(holders.map((path) => relative(SRC, path))).toEqual(["inbox/inboxPanelChunk.ts"]);
});

/** The file a relative `specifier` names from `importer`, or null for any other specifier. */
function resolveRelative(importer: string, specifier: string): string | null {
  if (!specifier.startsWith(".")) return null;
  const base = join(dirname(importer), specifier);
  const candidates = [base, `${base}.ts`, `${base}.tsx`, join(base, "index.ts"), join(base, "index.tsx")];
  return candidates.find((candidate) => existsSync(candidate) && statSync(candidate).isFile()) ?? null;
}

/**
 * The static value-import graph from one module. Regexes over source: they miss runtime-built
 * specifiers, which the client uses only in `import.meta.glob`.
 */
function staticGraph(entry: string): Set<string> {
  const staticFrom = /from\s+["']([^"']+)["']/gu;
  const valueTextOf = (path: string): string =>
    readFileSync(path, "utf8")
      .split("\n")
      .filter((line) => !/^\s*import\s+type\b/u.test(line) && !/^\s*export\s+type\b/u.test(line))
      .join("\n");
  const reachable = new Set<string>([entry]);
  const queue = [entry];
  while (queue.length > 0) {
    const current = queue.pop() as string;
    if (/\.test\.tsx?$/u.test(current)) continue;
    for (const match of valueTextOf(current).matchAll(staticFrom)) {
      const next = resolveRelative(current, match[1] ?? "");
      if (next !== null && !reachable.has(next)) {
        reachable.add(next);
        queue.push(next);
      }
    }
  }
  return reachable;
}

function entryStaticGraph(): Set<string> {
  return staticGraph(join(SRC, "main.tsx"));
}

it("#4517 no lazy chunk is already in the entry's static graph", () => {
  // An `import()` of code the entry already loads statically fetches nothing new: the bundler
  // keeps it in the entry chunk (#4517: CardDetail rode in through the `cards/` barrels).
  const dynamicTo = /import\(\s*["']([^"']+)["']/gu;
  const reachable = entryStaticGraph();
  expect(reachable.size).toBeGreaterThan(100);
  // Small loaders whose payloads sit behind lazy imports this file guards.
  const allowed = new Map<string, string>([
    ["cards/chinese.ts", "payload rides its lazy glob beside the engine"],
    ["audio/sfxLoader.ts", "recipes ride its lazy import"],
  ]);
  const offenders: string[] = [];
  for (const importer of [...reachable].sort()) {
    if (/\.test\.tsx?$/u.test(importer)) continue;
    for (const match of readFileSync(importer, "utf8").matchAll(dynamicTo)) {
      const target = resolveRelative(importer, match[1] ?? "");
      if (target === null || !reachable.has(target)) continue;
      const rel = relative(SRC, target);
      if (allowed.has(rel)) continue;
      offenders.push(`${relative(SRC, importer)} → ${rel}`);
    }
  }
  expect(offenders.sort()).toEqual([]);
  expect([...allowed.keys()].sort()).toEqual(["audio/sfxLoader.ts", "cards/chinese.ts"]);
});

it("R9596000 a language's loader is in no static graph, and nothing names its files but a lazy glob", () => {
  // Its files are the language's own reader's to download: the entry reaches the loader through an `import()` alone.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable).toContain("i18n/i18n.ts");
  expect(reachable.has("i18n/languages.ts")).toBe(false);
  const loader = readFileSync(join(SRC, "i18n/languages.ts"), "utf8");
  expect(loader.match(/import\.meta\.glob/gu)?.length).toBeGreaterThanOrEqual(2);
  // An eager glob holds the files' addresses (R9564000), never their words.
  const eager = loader.split("import.meta.glob").filter((glob) => glob.includes("eager: true"));
  for (const glob of eager) expect(glob).toContain('query: "?url"');
  const named = sources(SRC).filter((path) => /["'][^"'\n]*cards\/languages\//u.test(readFileSync(path, "utf8")));
  expect(named.map((path) => relative(SRC, path))).toEqual(["i18n/languages.ts"]);
});

it("R9600000 the offer's table is loaded on demand", () => {
  // Every visit's entry chunk holds when to ask (net/languageOffer.ts); the words, the countries and the row arrive with an offer.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable).toContain("net/languageOffer.ts");
  for (const lazy of ["i18n/offerTable.ts", "i18n/LanguageOffer.tsx"]) expect(reachable.has(lazy), lazy).toBe(false);
});

it("#4714 the entry's static graph holds neither the cosmetic offers nor the music player", () => {
  // The music player rides the app's audio, which `main.tsx` imports after first paint.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable.size).toBeGreaterThan(100);
  expect(reachable).toContain("cards/versions.ts");
  expect(reachable).toContain("cards/FullScreenArt.tsx");
  for (const lazy of ["wire/generated/cosmeticOffers.ts", "audio/music.ts", "audio/musicData.ts"]) {
    expect(reachable.has(lazy), lazy).toBe(false);
  }
});

it("#6061 the entry's static graph holds no 404 screen", () => {
  // `main.tsx` draws the 404's game through a lazy chunk; a static importer would pull it back.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable.size).toBeGreaterThan(100);
  for (const lazy of ["notfound/NotFoundPlay.tsx", "notfound/lost.ts", "game/ChoiceCard.tsx"]) {
    expect(reachable.has(lazy), lazy).toBe(false);
  }
  expect(readFileSync(join(SRC, "main.tsx"), "utf8")).toMatch(/import\(\s*["']\.\/notfound\/NotFoundPlay\.tsx["']\s*\)/u);
});

it("#8811 the entry's static graph holds neither the animation planner, the move rules nor the Dev tools", () => {
  // A running match brings the first two, and the Dev dialog's `lazy()` the third; a static importer
  // would pull them back.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable.size).toBeGreaterThan(100);
  expect(reachable).toContain("routes/DevButton.tsx");
  for (const lazy of ["game/animations.ts", "game/actions.ts", "routes/DevTools.tsx"]) {
    expect(reachable.has(lazy), lazy).toBe(false);
  }
});

it("R9337000 no Puzzles menu reaches the board or game/Game.tsx through static imports", () => {
  const reachable = new Set([...staticGraph(join(SRC, "puzzles/PuzzlesPage.tsx"))].map((path) => relative(SRC, path)));
  for (const menu of ["puzzles/Hub.tsx", "puzzles/RushScreen.tsx", "puzzles/BattleScreen.tsx", "puzzles/LazyPuzzleBoard.tsx"]) {
    expect(reachable).toContain(menu);
  }
  for (const lazy of ["puzzles/PuzzleBoard.tsx", "puzzles/BgPuzzleBoard.tsx", "battlegrounds/BattlegroundsScreen.tsx", "game/Game.tsx"]) {
    expect(reachable.has(lazy), lazy).toBe(false);
  }
});

it("R9961000 the landing reaches Battlegrounds' code only through a dynamic import", () => {
  // A player with no Battlegrounds games downloads none of it (routes/landing.tsx asks only when a visit's roll says so).
  const landing = new Set([...staticGraph(join(SRC, "routes/landing.tsx"))].map((path) => relative(SRC, path)));
  expect(landing).toContain("stats/battlegroundsTally.ts");
  const entry = [...entryStaticGraph()].map((path) => relative(SRC, path));
  for (const path of [...landing, ...entry]) {
    expect(path.startsWith("battlegrounds/") || path === "net/battlegrounds.ts", path).toBe(false);
  }
  expect(readFileSync(join(SRC, "routes/landing.tsx"), "utf8")).toMatch(/import\(\s*"\.\.\/battlegrounds\/landingFan\.ts"\s*\)/u);
});

it("#9059 the entry's static graph holds neither the inbox panel nor the match result", () => {
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable.size).toBeGreaterThan(100);
  expect(reachable).toContain("inbox/InboxBell.tsx");
  for (const lazy of ["inbox/InboxPanel.tsx", "inbox/RecentSection.tsx", "daily/DailyClockPill.tsx", "game/Result.tsx", "game/TheirHand.tsx"]) {
    expect(reachable.has(lazy), lazy).toBe(false);
  }
});

it("#10510 the duel board's static graph holds no Jlards shop/queue module", () => {
  // Board.tsx, Game.tsx, Hand.tsx and Zone.tsx draw the shop, the purse, the premove strip and marks
  // and the deal layer through `jlardsChunks.ts` alone; a static importer would pull them back into
  // the duel chunk.
  const lazy = ["jlards/Shop.tsx", "jlards/Purse.tsx", "jlards/Premoves.tsx", "jlards/HandDeal.tsx"];
  for (const entry of ["game/Board.tsx", "game/Game.tsx", "game/Hand.tsx", "game/Zone.tsx"]) {
    const reachable = new Set([...staticGraph(join(SRC, entry))].map((path) => relative(SRC, path)));
    for (const module of lazy) expect(reachable.has(module), `${entry} → ${module}`).toBe(false);
  }
  // The hooks stay static: the queue's state and the docked media query are no chunk.
  const board = new Set([...staticGraph(join(SRC, "game/Board.tsx"))].map((path) => relative(SRC, path)));
  for (const kept of ["jlards/usePremoves.ts", "jlards/useShopDocked.ts", "jlards/jlardsChunks.ts"]) {
    expect(board).toContain(kept);
  }
  // The entry's static graph holds none of them either, and only the chunk module imports them dynamically.
  const entry = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(entry.size).toBeGreaterThan(100);
  for (const module of lazy) expect(entry.has(module), module).toBe(false);
  const dynamicJlards = (specifier: string): boolean => lazy.some((module) => specifier.split("/").pop() === module.split("/").pop());
  const holders = sources(SRC).filter((path) => [...readFileSync(path, "utf8").matchAll(/import\(\s*["']([^"']+)["']\s*\)/gu)].some((match) => dynamicJlards(match[1] ?? "")));
  expect(holders.map((path) => relative(SRC, path))).toEqual(["jlards/jlardsChunks.ts"]);
});

it("#10510 the layout of every Jlards slot loads with the board, never with an entry's chunk", () => {
  // A slot's rules in a sheet only an `import()` reaches would arrive with the entry and move the board's rows.
  const sheetsOf = (path: string): string[] =>
    [...readFileSync(path, "utf8").matchAll(/^import\s+["']([^"']+\.css)["']/gmu)].map((match) => relative(SRC, join(dirname(path), match[1] ?? "")));
  const loaded = new Set([...staticGraph(join(SRC, "game/Board.tsx"))].filter((path) => /\.tsx?$/u.test(path)).flatMap(sheetsOf));
  expect(loaded).toContain("game/board.css");
  const rulesOf = (sheet: string): ReturnType<typeof parseSheet>["rules"] => parseSheet(readFileSync(join(SRC, sheet), "utf8")).rules;

  // Each slot has its place from the board's own sheets.
  const placed = (selector: string, property: string): string[] =>
    [...loaded].flatMap((sheet) => rulesOf(sheet).filter(({ selectors, decls }) => selectors.includes(selector) && decls.has(property)).map(() => sheet));
  const docked = '.board[data-shop="docked"]';
  for (const [selector, property] of [
    [docked, "grid-template-columns"],
    [docked, "grid-template-rows"],
    [docked, "--card-h"],
    [`${docked} > .field`, "grid-row"],
    [`${docked} > .control-bar`, "grid-row"],
    [`${docked} > .seat-you`, "grid-row"],
    [`${docked} > .hand-you`, "grid-row"],
    [`${docked} > :is(.jl-dock, .log)`, "grid-row"],
    [`${docked} > .log`, "display"],
    [".board[data-shop] .hero", "--hero-w"],
    [".jl-dock", "container-type"],
    [".seat > .jl-purse", "display"],
    [".jl-valor-track", "width"],
    [".board .jl-shop-toggle", "padding"],
    [".jl-shop-toggle-mana", "min-width"],
    [".jl-premoves", "position"],
    [".jl-marks", "position"],
    [".board .jl-mark", "min-width"],
  ] as const) {
    expect(placed(selector, property), `${selector} { ${property} }`).not.toEqual([]);
  }

  // And a sheet that comes with an entry sets none: neither the board's grid nor a slot's own box.
  const late = ["Shop.tsx", "Purse.tsx", "Premoves.tsx", "HandDeal.tsx"].flatMap((entry) => sheetsOf(join(SRC, "jlards", entry))).filter((sheet) => !loaded.has(sheet));
  expect(late).toEqual(["jlards/shop.css", "jlards/premoves.css", "jlards/handDeal.css"]);
  const slot = /\[data-shop|^(?:\.[\w-]+(?:\s*>)?\s+)?\.(?:jl-dock|jl-purse|jl-shop-toggle(?:-\w+)?|jl-premoves|jl-marks|jl-mark)$/u;
  const offenders = late.flatMap((sheet) => rulesOf(sheet).flatMap(({ selectors }) => selectors.filter((selector) => slot.test(selector) && selector !== ".jl-pile > .jl-marks").map((selector) => `${sheet}: ${selector}`)));
  expect(offenders).toEqual([]);
});

it("#3499 the entry's static graph holds none of the showcase's stats", () => {
  // The record in words is drawn at once; the stats and their stage come through `PlayerStatsCard.tsx`'s `lazy()`.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable).toContain("stats/PlayerStatsCard.tsx");
  expect(reachable).toContain("stats/record.ts");
  for (const lazy of ["stats/TableShowcase.tsx", "stats/showcase.ts", "stats/StatShowcase.tsx"]) {
    expect(reachable.has(lazy), lazy).toBe(false);
  }
});

/**
 * #9112: the painters that load with the scene tables, each with a runtime string of its own: drawing data the
 * minifier keeps, found in `src` outside the tests only in that file.
 */
const PAINTER_PROBES: Readonly<Record<string, string>> = {
  "cards/art/stinkyscape.ts": "M-40 0A40 11 0 0 1 40 0L26 0A26 6 0 0 0 -26 0Z",
  "cards/art/stinkyscapeplus.ts": "#e0561a",
  "cards/art/traininggrounds.ts": "M-8 -10L4 -10L-4 0L8 0L-6 12M-2 -16L-2 -12M2 14L2 18",
  "cards/art/starshipHulls.ts": "courier-post",
  "cards/art/starshipModules.ts": "M-7 -1.2Q-3.5 -2.6 0 -1.2T7 -1.2M-7 1.4Q-3.5 0 0 1.4T7 1.4",
};

it("#9112 the entry's static graph holds no card painter", () => {
  // The scene tables' chunk brings them, and the small modules hold what the entry reads without drawing; a
  // static importer would pull a painter back. `fx/` may import them: only lazy chunks reach it.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable.size).toBeGreaterThan(100);
  for (const kept of ["svg.ts", "stinkySubject.ts", "yardSubject.ts", "starshipParts.ts"]) expect(reachable).toContain(`cards/art/${kept}`);
  for (const lazy of Object.keys(PAINTER_PROBES)) {
    expect(existsSync(join(SRC, lazy)), lazy).toBe(true);
    expect(reachable.has(lazy), lazy).toBe(false);
  }
});

/** #3499: two dioramas' own slice names, runtime strings found in `src` outside the tests only in their files. */
const DIORAMA_PROBES: Readonly<Record<string, string>> = {
  "cards/art/dioramas/core/myPawn.ts": "enemy pieces",
  "cards/art/dioramas/stinkyscapeplus/foreshadow.ts": "cables and ore",
};

it("#3499 the entry's static graph holds no Mythic's diorama", () => {
  // One file a card, so each new Mythic would add to every visitor's first load. They ride the scene tables' chunk;
  // `index.ts`, which the faces read them through, keeps to the slot it fills.
  const reachable = new Set([...entryStaticGraph()].map((path) => relative(SRC, path)));
  expect(reachable).toContain("cards/art/dioramas/index.ts");
  expect([...reachable].filter((path) => path === "cards/art/dioramas/table.ts" || /^cards\/art\/dioramas\/[^/]+\//u.test(path))).toEqual([]);
  const table = join(SRC, "cards/art/dioramas/table.ts");
  const importers = sources(SRC).filter((path) => {
    // `import type` lines emit no bytes: only a value import joins the chunk.
    const text = readFileSync(path, "utf8").split("\n").filter((line) => !/^\s*import\s+type\b/u.test(line)).join("\n");
    return [...text.matchAll(/(?:from\s+|import\(\s*)["']([^"']+)["']/gu)].some((match) => resolveRelative(path, match[1] ?? "") === table);
  });
  expect(importers.map((path) => relative(SRC, path))).toEqual(["cards/art/sceneData.ts"]);
});

it("#9112 #3499 each painter's and diorama's probe is in its file alone", () => {
  const files = sources(SRC).map((path): [string, string] => [relative(SRC, path), readFileSync(path, "utf8")]);
  for (const [holder, probe] of Object.entries({ ...PAINTER_PROBES, ...DIORAMA_PROBES })) {
    expect(files.filter(([, text]) => text.includes(probe)).map(([rel]) => rel)).toEqual([holder]);
  }
});

it("#7553 no component spec reaches the app entry, its route map or the hotseat dev route", () => {
  // `main.tsx` mounts at `#root` as a module side effect and `routes/chunks.tsx` pulls the
  // dev-only `window.__jackioh` globals (`routes/dev/hotseat.tsx`) into the specs' typecheck, where
  // they collide with `e2e/support/types.ts`. A route screen a component spec mounts (the lobby's)
  // reaches the shared wait through `shell/Loading.tsx` instead, or `pnpm --dir e2e
  // typecheck:component` fails and the specs throw `index.html is missing #root` while loading.
  // Unlike the chunk guards above, `import type` counts too: the typecheck follows it into the
  // same collision.
  const E2E = join(WEB, "../../e2e");
  const COMPONENT = join(E2E, "cypress/component");
  function specs(dir: string): string[] {
    return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) return specs(path);
      return entry.name.endsWith(".cy.tsx") ? [path] : [];
    });
  }
  // `@jackioh/*` as the component specs' tsconfig maps them; the json sidecars are leaves.
  const ALIAS: Record<string, string> = {
    "@jackioh/shared": "wire/index.ts",
    "@jackioh/engine": "wire/engine.ts",
    "@jackioh/engine/config": "wire/engineConfig.ts",
    "@jackioh/validator": "wire/validator.ts",
    "@jackioh/cards": "wire/cards.ts",
    "@jackioh/ai": "wire/ai.ts",
    "@jackioh/ai/config": "wire/ai.ts",
    "@jackioh/run": "wire/run.ts",
    "@jackioh/server-config": "wire/serverConfig.ts",
  };
  function nextOf(current: string, specifier: string): string | null {
    if (specifier.startsWith("@jackioh/")) {
      const target = ALIAS[specifier];
      if (target === undefined) return null;
      const path = join(SRC, target);
      return existsSync(path) ? path : null;
    }
    return resolveRelative(current, specifier);
  }
  const entries = [...specs(COMPONENT), join(E2E, "support/component.tsx")];
  expect(entries.map((path) => basename(path))).toContain("lobby-screen.cy.tsx");
  expect(entries.length).toBeGreaterThan(10);
  const staticFrom = /from\s+["']([^"']+)["']/gu;
  const dynamicTo = /import\(\s*["']([^"']+)["']/gu;
  const reachable = new Set<string>(entries);
  const queue = [...entries];
  while (queue.length > 0) {
    const current = queue.pop() as string;
    const text = readFileSync(current, "utf8");
    const specifiers = [...text.matchAll(staticFrom), ...text.matchAll(dynamicTo)].map((match) => match[1] ?? "");
    for (const specifier of specifiers) {
      const next = nextOf(current, specifier);
      if (next !== null && !reachable.has(next)) {
        reachable.add(next);
        queue.push(next);
      }
    }
  }
  expect(reachable.size).toBeGreaterThan(100);
  const banned = new Set([join("main.tsx"), join("routes", "chunks.tsx"), join("routes", "dev", "hotseat.tsx")]);
  const offenders = [...reachable].map((path) => relative(SRC, path)).filter((rel) => banned.has(rel));
  expect(offenders.sort()).toEqual([]);
});

it("#4714 only cards/versions.ts names the cosmetic offers' module, through a dynamic import", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const namers = files.filter((path) => /cosmeticOffers\.ts/u.test(readFileSync(path, "utf8")));
  expect(namers.map((path) => relative(SRC, path))).toEqual(["cards/versions.ts"]);
  const loader = readFileSync(join(SRC, "cards/versions.ts"), "utf8");
  expect(loader).not.toMatch(/from\s+["'][^"']*cosmeticOffers\.ts["']/u);
  expect(loader).toMatch(/import\(\s*["'][^"']*cosmeticOffers\.ts["']\s*\)/u);
});

it("#4435 no non-test module names flavour.json except cards/flavour.ts, which never imports it statically", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const namers = files.filter((path) => /flavour\.json/u.test(readFileSync(path, "utf8")));
  expect(namers.map((path) => relative(SRC, path))).toEqual(["cards/flavour.ts"]);
  const loader = readFileSync(join(SRC, "cards/flavour.ts"), "utf8");
  expect(loader).not.toMatch(/from\s+["'][^"']*flavour\.json["']/u);
  expect(loader).toContain("import(");
});

it("#4435 importing landing and engine leaves flavourNow() null", () => {
  expect(flavourNow()).toBeNull();
});

it("#4222 no non-test module statically imports scene data", () => {
  const files = sources(SRC);
  expect(files.length).toBeGreaterThan(100);
  const staticFrom = /from\s+["']([^"']+)["']/gu;
  const importsSceneData = (specifier: string): boolean => {
    const base = specifier.split("/").pop() ?? "";
    if (!base.endsWith(".ts")) return false;
    if (base === "sceneData.ts" || base === "figureKit.ts") return true;
    if (base.startsWith("sceneKit")) return true;
    return base.includes("Recipes");
  };
  const exempt = new Set<string>();
  const offenders = files.filter((path) => {
    const rel = relative(SRC, path);
    const base = basename(rel);
    const dataFile =
      rel === "cards/art/sceneData.ts" ||
      (rel.startsWith("cards/art/") && (base.startsWith("sceneKit") || base === "figureKit.ts" || base.includes("Recipes")));
    if (dataFile) {
      exempt.add(rel);
      return false;
    }
    // `import type` lines emit no bytes: only a value import joins the chunk.
    const text = readFileSync(path, "utf8")
      .split("\n")
      .filter((line) => !/^\s*import\s+type\b/.test(line))
      .join("\n");
    return [...text.matchAll(staticFrom)].some((match) => importsSceneData(match[1] ?? ""));
  });
  expect(offenders.map((path) => relative(SRC, path))).toEqual([]);
  for (const name of ["cards/art/sceneKit.ts", "cards/art/figureKit.ts", "cards/art/sceneRecipes.ts"]) {
    expect(exempt, name).toContain(name);
  }
});

describe.skipIf(NO_BUILD)("#3499 first load", () => {
  /** The entry script and every file it preloads, as files under the built site. */
  function entryAndPreloads(): string[] {
    const html = readFileSync(join(BUILT, "index.html"), "utf8");
    const entry = /<script[^>]*type="module"[^>]*src="([^"]+)"[^>]*>/u.exec(html)?.[1];
    expect(entry, "no module entry script in dist/index.html").toBeDefined();
    const preloads = [...html.matchAll(/<link[^>]*rel="modulepreload"[^>]*href="([^"]+)"[^>]*>/gu)].map(
      (match) => match[1],
    );
    const files = [entry, ...preloads]
      .filter((href): href is string => typeof href === "string")
      .map((href) => join(BUILT, (href.split(/[#?]/u)[0] ?? href).replace(/^\//u, "")));
    for (const file of files) expect(existsSync(file), file).toBe(true);
    return files;
  }

  /**
   * The first and newest notes, and the newest title if multi-word: a one-word title can be a term
   * the client prints itself ("Overload", #4751).
   */
  function probes(): string[] {
    const patches = JSON.parse(readFileSync(PATCHES, "utf8")) as {
      readonly notes?: unknown;
      readonly player?: { readonly title?: unknown };
    }[];
    if (!Array.isArray(patches) || patches.length === 0) throw new Error("patches.json is not a list of patches");
    const notes = [patches[0]?.notes, patches.at(-1)?.notes];
    expect(notes.every((probe) => typeof probe === "string" && probe.length > 0)).toBe(true);
    const title = patches.at(-1)?.player?.title;
    expect(typeof title === "string" && title.length > 0).toBe(true);
    const found = typeof title === "string" && /\s/u.test(title.trim()) ? [...notes, title] : notes;
    return found.filter((probe): probe is string => typeof probe === "string");
  }

  it("#3499 the entry chunk and its preloads hold no patch-notes text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    for (const probe of probes()) {
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4130 the entry chunk and its preloads hold no sound tables", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // A line, the voice manifest's encoding and one of card-audio.json5's voices; each must be in some
    // built script, or it would pass vacuously.
    const soundProbes = ["Stand behind me. Way behind.", "aac-lc 44100 stereo 80k", "sapi-bureaucrat"];
    const scripts = [...builtScripts().values()];
    for (const probe of soundProbes) {
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#9418 no built script holds the json5 parser or a table's comments", () => {
    const parserProbes = ["JSON5: invalid character", "JSON5: invalid end of input"];
    const commentProbes = ["voices that speak its lines and the effects beside", "the signature animation of every Core card"];
    // Not vacuous: the installed parser and the tables' own text hold them.
    const parser = readFileSync(join(WEB, "node_modules/json5/dist/index.mjs"), "utf8");
    for (const probe of parserProbes) expect(parser).toContain(probe);
    const tables = ["audio/card-audio.json5", "fx/cards/core.json5"].map((path) => readFileSync(join(SRC, path), "utf8")).join("\n");
    for (const probe of commentProbes) expect(tables).toContain(probe);
    const scripts = builtScripts();
    expect(scripts.size).toBeGreaterThan(0);
    for (const [name, text] of scripts) {
      for (const probe of [...parserProbes, ...commentProbes]) expect(text, name).not.toContain(probe);
    }
  });

  it("#4180 the entry chunk and its preloads hold no Chinese card name", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    const cards = JSON.parse(readFileSync(join(WEB, "../../crates/cards/chinese.json"), "utf8")) as Record<string, { name?: unknown }>;
    const ids = Object.keys(cards).filter((id) => id !== "//");
    const first = cards[ids[0] ?? ""];
    const last = cards[ids.at(-1) ?? ""];
    const terms = JSON.parse(readFileSync(join(WEB, "../../crates/cards/chinese-terms.json"), "utf8")) as { radiant?: unknown };
    const probes = [first?.name, last?.name, terms.radiant];
    expect(ids.length).toBeGreaterThan(0);
    expect(probes.every((probe) => typeof probe === "string" && probe.length > 0)).toBe(true);
    for (const probe of probes) {
      for (const text of texts) expect(text).not.toContain(probe as string);
    }
  });

  it("#4435 the entry chunk and its preloads hold no flavour line or artist credit", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    const catalogText = readFileSync(join(WEB, "../../crates/cards/catalog.json"), "utf8");
    const chineseText = readFileSync(join(WEB, "../../crates/cards/chinese.json"), "utf8");
    const sidecar = JSON.parse(readFileSync(join(WEB, "../../crates/cards/flavour.json"), "utf8")) as Record<
      string,
      { flavour?: unknown; artist?: unknown }
    >;
    const ids = Object.keys(sidecar).filter((id) => id !== "//");
    expect(ids.length).toBeGreaterThan(0);
    // A probe string that also occurs in the catalog or the Chinese tables proves nothing.
    const unique = (value: unknown): value is string =>
      typeof value === "string" && value.length > 0 && !catalogText.includes(value) && !chineseText.includes(value);
    const flavours = ids.map((id) => sidecar[id]?.flavour).filter(unique);
    const artists = ids.map((id) => sidecar[id]?.artist).filter(unique);
    expect(flavours.length).toBeGreaterThan(0);
    const probes = [flavours[0], flavours.at(-1), artists[0] ?? flavours[Math.floor(flavours.length / 2)]];
    expect(probes.every((probe) => typeof probe === "string" && probe.length > 0)).toBe(true);
    for (const probe of probes) {
      for (const text of texts) expect(text).not.toContain(probe as string);
    }
  });

  it("#4222 the entry chunk and its preloads hold no scene kit or recipe text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Each occurs in `src` only in the scene data, its tests or `ART.md`.
    const sceneProbes = ["bone-scarecrow", "pose-genuflect", "item-trunk-club"];
    for (const probe of sceneProbes) {
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#9112 #3499 the entry chunk and its preloads hold no card painter or diorama", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Each must be in some built script, or it would pass vacuously.
    const scripts = [...builtScripts().values()];
    for (const probe of Object.values({ ...PAINTER_PROBES, ...DIORAMA_PROBES })) {
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4517 the entry chunk and its preloads hold no card-history text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings (minification keeps them) found in `src` only in the history view.
    const historyProbes = ["Loading this card's history…", "This card's history didn't load.", "No patch has recorded this card."];
    for (const probe of historyProbes) {
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4517 the entry chunk and its preloads hold no account-screen text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings found in `src` only in the account screen; not the sign-out buttons' words,
    // which stay in the entry.
    const accountProbes = [
      "Signing out forgets this session on this device and revokes it.",
      "Loading your account…",
      "Member since",
    ];
    for (const probe of accountProbes) {
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4444 the entry chunk and its preloads hold no friends-drawer text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings found in `src` only in the drawer panels.
    const drawerProbes = ["Show earlier messages", "See all friends", "Daily challenge"];
    for (const probe of drawerProbes) {
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#9059 the entry chunk and its preloads hold no inbox-panel text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings found in `src` only in the panel; each must be in some built script, or it
    // would pass vacuously.
    const inboxProbes = ["Waiting on you", "Nothing is waiting for you.", "Couldn't check {lists}."];
    const scripts = [...builtScripts().values()];
    for (const probe of inboxProbes) {
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4428 the entry chunk and its preloads hold no sfx recipes", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // A dotted run of recipe ids from the bundler's id switch (never dotted elsewhere), and two
    // oscillator words the entry's audio never uses. Constant names would pass vacuously: the
    // minifier renames them.
    const sfxProbes = ["trapSet.trapSting.spell.mana", "sawtooth", "bandpass"];
    for (const probe of sfxProbes) {
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  /** Every built script's text, by name. */
  function builtScripts(): Map<string, string> {
    const assets = join(BUILT, "assets");
    return new Map(
      readdirSync(assets)
        .filter((name) => name.endsWith(".js"))
        .map((name): [string, string] => [name, readFileSync(join(assets, name), "utf8")]),
    );
  }

  it("#4714 the entry chunk and its preloads hold no cosmetic offers", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // The minifier writes an offer's ids as one dotted string, so probe dotted runs of three. Each
    // must be in some built script, or it would pass vacuously.
    const offers = Object.values(COSMETIC_OFFERS);
    const probes = [offers[0]?.slice(0, 3), offers.at(-1)?.slice(-3)].map((ids) => (ids ?? []).join("."));
    const scripts = [...builtScripts().values()];
    for (const probe of probes) {
      expect(probe.split(".")).toHaveLength(3);
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#10039 the entry chunk and its preloads hold no cosmetic's name", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Names no other text of `src` holds; each must be in some built script, or it would pass vacuously.
    const nameProbes = ["foil-holo-sweep", "picture-paperclip", "frame-carved-wood"].map((id) => COSMETIC_NAMES[id] ?? "");
    const scripts = [...builtScripts().values()];
    for (const probe of nameProbes) {
      expect(probe).not.toBe("");
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4714 the entry chunk and its preloads hold no music player", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings found in `src` only in the music modules; each must be in some built
    // script, or it would pass vacuously.
    const musicProbes = ["preloadIntros", "resetResume", "a sting needs a handoff within its file"];
    const scripts = [...builtScripts().values()];
    for (const probe of musicProbes) {
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#6061 the entry chunk and its preloads hold no 404-screen text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings found in `src` only in the 404 screen; each must be in some built script,
    // or it would pass vacuously.
    const notFoundProbes = ["Pick a card, any card.", "not-found-ways", "not-found-lost"];
    const scripts = [...builtScripts().values()];
    for (const probe of notFoundProbes) {
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#6217 the entry chunk and its preloads hold no practice-worker text", () => {
    const texts = entryAndPreloads().map((file) => readFileSync(file, "utf8"));
    // Runtime strings found in `src` only in the practice host and its worker (#6217: the setup
    // boots the worker from the page's handed engine module, so the first load fetches no more);
    // each must be in some built script, or it would pass vacuously.
    const workerProbes = ["the practice worker couldn't start", "the practice engine didn't load"];
    const scripts = [...builtScripts().values()];
    for (const probe of workerProbes) {
      expect(scripts.some((text) => text.includes(probe)), `no built script holds ${probe}`).toBe(true);
      for (const text of texts) expect(text).not.toContain(probe);
    }
  });

  it("#4222 the practice worker's bundle holds no scene data", () => {
    const assets = join(BUILT, "assets");
    const scripts = readdirSync(assets).filter((name) => name.endsWith(".js"));
    expect(scripts.length).toBeGreaterThan(0);
    const workers = scripts.filter((name) => {
      const text = readFileSync(join(assets, name), "utf8");
      return text.includes("the practice engine didn't load");
    });
    expect(workers.length).toBeGreaterThan(0);
    const sceneProbes = ["bone-scarecrow", "pose-genuflect", "item-trunk-club", ...Object.values(PAINTER_PROBES)];
    for (const name of workers) {
      const text = readFileSync(join(assets, name), "utf8");
      for (const probe of sceneProbes) expect(text, name).not.toContain(probe);
    }
  });

  it("#3499 no built script, a worker's included, holds patch-meta.ts's disk reader or patch-meta.browser.ts's bundle", () => {
    // A bundle without `patchMeta()` (a worker's) would take one of these readers, and with it
    // the 650 KB patch history.
    const assets = join(BUILT, "assets");
    const scripts = readdirSync(assets).filter((name) => name.endsWith(".js"));
    expect(scripts.length).toBeGreaterThan(0);
    const readers = scripts.filter((name) => {
      const text = readFileSync(join(assets, name), "utf8");
      return text.includes("holds an entry with no version") || text.includes("holds a patch with no version string");
    });
    expect(readers).toEqual([]);
  });

  it("#6256 R3127000 404.html links a stylesheet for every class of its fallback that the build styles", () => {
    // 404.html runs no script when the entry fails to load, so its fallback has only the stylesheets it links,
    // the entry's (#6061 moved the hand's rules into the 404 screen's lazy chunk, and the hand drew unstyled).
    const html = readFileSync(join(BUILT, "404.html"), "utf8");
    const doc = new DOMParser().parseFromString(html, "text/html");
    const fallback = doc.querySelector(`[data-testid="${shellTestid.notFoundStatic}"]`);
    if (fallback === null) throw new Error("404.html has no fallback");
    const classes = new Set([fallback, ...fallback.querySelectorAll("[class]")].flatMap((element) => [...element.classList]));
    const codeOf = (file: string): string => readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//gu, " ");
    const linked = [...doc.querySelectorAll('link[rel="stylesheet"]')]
      .map((link) => link.getAttribute("href") ?? "")
      .map((href) => codeOf(join(BUILT, (href.split(/[#?]/u)[0] ?? href).replace(/^\//u, ""))))
      .join("\n");
    const assets = join(BUILT, "assets");
    const built = readdirSync(assets)
      .filter((name) => name.endsWith(".css"))
      .map((name) => codeOf(join(assets, name)))
      .join("\n");
    const styles = (css: string, name: string): boolean => new RegExp(String.raw`\.${name}(?![\w-])`, "u").test(css);
    const styled = [...classes].filter((name) => styles(built, name));
    // Not vacuous: the hand's card is among them.
    expect(styled).toContain("nf-hand__card");
    expect(styled.filter((name) => !styles(linked, name))).toEqual([]);
  });

  it("#3499 the entry chunk and its preloads fit the gzip budget", () => {
    const files = entryAndPreloads().map((file) => readFileSync(file));
    expect(gzipSync(Buffer.concat(files)).length).toBeLessThanOrEqual(FIRST_LOAD_GZIP_BUDGET_BYTES);
  });
});
