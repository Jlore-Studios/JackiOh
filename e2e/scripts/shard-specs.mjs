// `node scripts/shard-specs.mjs [--smoke | --component] <k> <K>` (from e2e/): the e2e specs shard k of K runs in
// CI, as one comma-separated `--spec` list (.github/actions/e2e-shard). The daily super run
// (.github/workflows/super.yml) splits every spec over K jobs; a pull request's `e2e smoke`
// (.github/workflows/ci.yml) runs SMOKE plus the specs its changed cards reach (#5099), the
// specs it adds or code-changes (#5562), the specs that quote or path-name a fixture deck it adds
// or edits, or whose support helper does (#5924, #6151), and the specs SPEC_MAP lists for a folder
// it changes (#6013), with `--smoke`. Each job boots its own client and server, so R144's reseed at
// boot still gives every shard a fresh server.
// `--component-changed` (no k and K) prints the component specs a pull request plays in
// ci.yml's `e2e component (changed)`: those it edits and those SPEC_MAP lists for a folder it changes,
// within COMPONENT_CHANGED_BUDGET_S, or nothing (#6013).
// `--new` and `--component-new` (no k and K) print the e2e and the component specs a pull request adds, or
// nothing: ci.yml's `e2e smoke (new specs, run k/3)` plays each three times before it merges (#6014), since a spec
// that passes one time in three otherwise shows first in the daily run. The added paths come from
// JACKIOH_ADDED_PATHS (one a line), or with JACKIOH_SMOKE_DIFF=1 from the same diff.
//
// The split balances measured time: longest spec first, each to the shard with the least so far
// (WEIGHTS, seconds per spec on a CI runner; a spec not listed counts DEFAULT_WEIGHT). Within a shard
// the specs keep their numeric order, as a full run would play them. Every spec lands in exactly one
// shard for any K, so a new spec is never left out; refresh WEIGHTS when the timings drift. `--component` splits
// cypress/component/*.cy.tsx by COMPONENT_WEIGHTS the same way, for the super run's component jobs (#3439).
//
// SPEC_MAP (scripts/spec-map.json) lists, for every e2e and component spec, the paths whose change plays it
// on a pull request: a path ending in `/` is a folder and covers the files directly in it, any other path
// one file. Each spec's list holds at least the folders of the apps/web/src files it imports and the
// e2e/support files it imports, those files' own imports followed, and may name more by hand;
// apps/web/src/net/e2e-smoke-selection.test.ts holds the map to the tree, every spec in it once. The
// changed paths come from JACKIOH_CHANGED_PATHS (one a line), or with JACKIOH_SMOKE_DIFF=1 from the diff
// of the pull request's merge commit against its first parent, as `jackioh changed-cards` reads it; with
// neither, the map adds nothing.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const SPEC_DIR = "cypress/e2e";
const SUPPORT_DIR = "support";
const COMPONENT_DIR = "cypress/component";
const SPEC_MAP = "scripts/spec-map.json";
const DECK_DIR = "fixtures/decks";
const JACKIOH_BIN = "target/release/jackioh";
const CHANGED_CARDS_TIMEOUT_MS = 60_000;

/**
 * The per-pull-request smoke list (CLAUDE.md, CI), one spec per user-facing flow: 01 a
 * hotseat game and its replay hash, 06 a networked match, 10 the invite gate, 13 practice against the
 * AI, 19 the queue modes and a series, 51 the menus' shell (R3728000). Specs 46 (every menu on one
 * screen, R1581000) and 47 (every control's tap area under a finger, R2122000) run in the daily super
 * run only: issue #4092, an owner decision, cut them because each took a smoke shard to itself (7.1-7.7
 * and 5.6-6.0 minutes) and set the slowest chain through CI. Spec number prefixes, as WEIGHTS keys them.
 */
export const SMOKE = ["01", "06", "10", "13", "19", "51"];

/**
 * Seconds of WEIGHTS a pull request's extra specs may add per shard (#5099); today's heaviest smoke
 * shard is 82 s, and shards of about 285 s ran 8m 7s and 8m 57s (#3764).
 */
export const SMOKE_EXTRA_BUDGET_S = 120;
const NEVER_ADDED = ["46", "47"];

/**
 * Seconds of COMPONENT_WEIGHTS a pull request's `e2e component (changed)` job may play (#6013): with its
 * setup and the component dev server's first compile, about two to three minutes, the job stays well
 * inside ci.yml's eight. A spec heavier than the whole budget, and the first past it with all after it,
 * are left to the daily run.
 */
export const COMPONENT_CHANGED_BUDGET_S = 180;

/**
 * Seconds per spec on ubuntu-latest, Chrome and Electron's slower: CI run 36973335249 (main at
 * e762937, the TypeScript server). Specs 01, 06 and 19 are #2181's: the smoke shards run on a
 * 4-core runner against the release jackioh-server, Chrome for Testing 154 (main at 17d45db), each
 * spec's Cypress "Duration"; 19 then waited about 50 s in its All random test for the rating window to
 * widen after the rated game before it. #4485 has 19 reseed before each test and 51 shoot only with
 * `--expose shots=1`: their 39 and 73 are the Cypress "Duration" of a run of each on a 4-core sandbox
 * against the release server (19 took 39 s there, 51 took 73 s without the shots and 133 s with them),
 * until the smoke run on that pull request measures them; replace both with its "Duration".
 * Specs 29-36 are estimates (29-32 from the turns they play, spec 03's length per turn; 36 from its play-through of the Meditative set, about six
 * minutes in Chromium on a loaded machine); 50 from
 * its sampling windows (5 s idle + 8 s combat) plus its setup turns, until it has run (#3605);
 * 46 and 47 are #3728's estimates for its seven sizes (`MENU_SIZES`), scaled from 46's 52 s at two
 * sizes (#2181) and 47's 35 s at one, until each is measured;
 * once they have run, replace them with measured times (#79).
 * [WEIGHTS provenance begin] — generated by `node scripts/refresh-weights.mjs --write`, do not edit by hand
 * origins are per-spec above; no super-run provenance recorded yet
 * [WEIGHTS provenance end]
 */
const WEIGHTS = {
  "01": 82, "02": 124, "03": 30, "04": 46, "05": 20, "06": 17, "07": 38, "08": 170, "09": 32,
  "10": 4, "11": 26, "12": 43, "13": 49, "14": 22, "15": 17, "16": 28, "17": 55, "18": 51,
  "19": 39, "20": 28, "21": 20, "22": 28, "23": 11, "24": 26, "25": 36, "26": 11, "27": 4, "50": 90,
  "28": 25, "29": 40, "30": 25, "31": 25, "32": 15, "33": 15, "34": 20, "35": 20, "36": 360, "46": 180, "47": 200, "51": 73, "99": 1,
};
const DEFAULT_WEIGHT = 30;

/**
 * Seconds per component spec of 30 s or more, by file name: each spec's Cypress "Duration", the median of the
 * runs it passed in, as `node scripts/refresh-weights.mjs` prints the table (#6015).
 * [COMPONENT_WEIGHTS provenance begin] — generated by `node scripts/refresh-weights.mjs --write`, do not edit by hand
 * over the 10 super runs on `_staging` from 46357766231 (2026-11-30) to 48093893129 (2026-12-08)
 * [COMPONENT_WEIGHTS provenance end]
 * card-faces ran from 536 to 1858 s across them and card-diorama from 476 to 602. A spec not listed counts
 * DEFAULT_COMPONENT_WEIGHT.
 */
const COMPONENT_WEIGHTS = {
  "anomaly-moments.cy.tsx": 64, "arena-corners.cy.tsx": 65, "board-layout.cy.tsx": 38, "card-diorama.cy.tsx": 509,
  "card-faces.cy.tsx": 721, "deck-cosmetics.cy.tsx": 54, "deckbuilder-layout.cy.tsx": 236,
  "fx-gallery-captures.cy.tsx": 68, "fx-phone-frame.cy.tsx": 75, "fx-phone-living-game.cy.tsx": 95,
  "fx-signature-classic.cy.tsx": 37, "fx-signature-stinkyscape-1.cy.tsx": 109, "fx-signature-stinkyscape.cy.tsx": 37,
  "fx-signature.cy.tsx": 266, "fx-terminus.cy.tsx": 97, "meditative-faces.cy.tsx": 41, "starship-moments.cy.tsx": 175,
  "stinkyscape-scenes.cy.tsx": 50,
};
const DEFAULT_COMPONENT_WEIGHT = 10;

/** A component spec's weight, for `shardSpecs`. */
export function componentWeight(spec) {
  return COMPONENT_WEIGHTS[spec] ?? DEFAULT_COMPONENT_WEIGHT;
}

export function specWeight(spec) {
  return WEIGHTS[spec.slice(0, 2)] ?? DEFAULT_WEIGHT;
}

export function shardSpecs(specs, k, count, weight = specWeight) {
  const shards = Array.from({ length: count }, () => ({ load: 0, specs: [] }));
  const byWeight = [...specs].sort((a, b) => weight(b) - weight(a) || (a < b ? -1 : 1));
  for (const spec of byWeight) {
    let lightest = shards[0];
    for (const shard of shards) if (shard.load < lightest.load) lightest = shard;
    lightest.specs.push(spec);
    lightest.load += weight(spec);
  }
  return shards[k - 1].specs.sort();
}

/** The SMOKE specs among `specs`; throws unless each SMOKE prefix names exactly one of them. */
export function smokeSpecs(specs) {
  return SMOKE.map((prefix) => {
    const matches = specs.filter((spec) => spec.startsWith(`${prefix}-`));
    if (matches.length !== 1) {
      throw new Error(`smoke spec ${prefix} matches ${matches.length} files in ${SPEC_DIR}: ${matches.join(", ") || "none"}`);
    }
    return matches[0];
  });
}

function quotes(text, word) {
  return ['"', "'", "`"].some((quote) => text.includes(`${quote}${word}${quote}`));
}

/** True when `text` quotes the deck key (`"09-deckbuilder-a"`) or names its fixture path (`decks/09-deckbuilder-b.json`, as `cy.fixture` takes it). */
function namesDeck(text, key) {
  return quotes(text, key) || text.includes(`decks/${key}.json`);
}

/** The `support/*.ts` sources a spec source imports directly, from `"../../support/<name>"` with or without `.ts`; `support` maps file name (`busyBoard.ts`) to source. Not transitive. */
function importedSupport(text, support) {
  const found = [];
  for (const match of text.matchAll(/from\s+["']\.\.\/\.\.\/support\/([\w.-]+?)(?:\.ts)?["']/g)) {
    const source = support[`${match[1]}.ts`];
    if (source !== undefined) found.push(source);
  }
  return found;
}

/** Spec -> { how, cards }: "names" when its source quotes a changed card's id or catalog name, else "deals" when it quotes the id of a fixture deck holding one. */
export function reachedSpecs(ids, specs, { sources, decks, names }) {
  const reached = new Map();
  for (const spec of specs) {
    if (NEVER_ADDED.includes(spec.slice(0, 2))) continue;
    const text = sources[spec];
    const named = ids.filter((id) => quotes(text, id) || (names[id] !== undefined && quotes(text, names[id])));
    const dealt = ids.filter((id) => Object.entries(decks).some(([deck, cards]) => cards.includes(id) && quotes(text, deck)));
    if (named.length > 0) reached.set(spec, { how: "names", cards: named });
    else if (dealt.length > 0) reached.set(spec, { how: "deals", cards: dealt });
  }
  return reached;
}

/** Spec -> the ids of the changed fixture decks it quotes (#5924). `fixtures` are file names under fixtures/decks (`08-reserves-a.json`); a deck's key is its file name without `.json`, which check-fixtures.mjs holds to its `id`. A spec matches when its own source or a `support/` file it imports directly quotes the key or names `decks/<key>.json` (`namesDeck()`), never by a fixture's `spec` field. */
export function fixtureSpecs(fixtures, specs, world) {
  const found = new Map();
  for (const fixture of fixtures) {
    const key = fixture.replace(/\.json$/, "");
    for (const spec of specs) {
      if (NEVER_ADDED.includes(spec.slice(0, 2))) continue;
      const text = world.sources[spec] ?? "";
      const sources = [text, ...importedSupport(text, world.support ?? {})];
      if (!sources.some((source) => namesDeck(source, key))) continue;
      found.set(spec, [...(found.get(spec) ?? []), key]);
    }
  }
  return found;
}

/** True when `path` is `entry`, or sits directly in `entry`, a folder (ending in `/`). */
function covers(entry, path) {
  return entry.endsWith("/") ? path.startsWith(entry) && !path.slice(entry.length).includes("/") : path === entry;
}

/** Spec -> the entries of its list in `map` (one kind of SPEC_MAP) that a changed path in `paths` touches, for the specs it touches (#6013). */
export function mappedSpecs(map, paths) {
  const mapped = new Map();
  for (const [spec, entries] of Object.entries(map)) {
    const hit = entries.filter((entry) => paths.some((path) => covers(entry, path)));
    if (hit.length > 0) mapped.set(spec, hit);
  }
  return mapped;
}

/** SPEC_MAP, `{ e2e, component }`, from `root` (e2e/). */
export function readSpecMap(root) {
  return JSON.parse(readFileSync(join(root, SPEC_MAP), "utf8"));
}

/** The component specs `--component-changed` plays: those among `every` that `paths` edits, then those `mapped` lists, each lightest first (ties by file name), while their weights total at most COMPONENT_CHANGED_BUDGET_S; the rest are `left` to the daily run. */
export function componentSelection(every, paths, mapped) {
  const edited = every.filter((spec) => paths.includes(`e2e/${COMPONENT_DIR}/${spec}`));
  const byWeight = (a, b) => componentWeight(a) - componentWeight(b) || (a < b ? -1 : 1);
  const order = [
    ...edited.sort(byWeight),
    ...[...mapped.keys()].filter((spec) => every.includes(spec) && !edited.includes(spec)).sort(byWeight),
  ];
  const specs = [];
  const left = [];
  let load = 0;
  for (const spec of order) {
    if (left.length === 0 && load + componentWeight(spec) <= COMPONENT_CHANGED_BUDGET_S) {
      specs.push(spec);
      load += componentWeight(spec);
    } else {
      left.push(spec);
    }
  }
  return { specs, edited, left, load, budget: COMPONENT_CHANGED_BUDGET_S };
}

/** SMOKE, then the edited specs (#5562) and the specs quoting an edited fixture deck (#5924), then the specs SPEC_MAP lists for a changed folder (`mapped`, #6013), then the reached specs, "names" before "deals", each lightest first (ties by file name), while their weights total at most SMOKE_EXTRA_BUDGET_S * count. The first spec past the budget and all after it are `left` to the daily run, as is an edited spec heavier than one shard's SMOKE_EXTRA_BUDGET_S. */
export function smokeSelection(every, ids, edited, count, world, fixtures = [], mapped = new Map()) {
  const smoke = smokeSpecs(every);
  const reached = reachedSpecs(ids, every.filter((spec) => !smoke.includes(spec)), world);
  const known = new Set(every);
  for (const spec of edited ?? []) {
    if (!known.has(spec) || smoke.includes(spec) || NEVER_ADDED.includes(spec.slice(0, 2))) continue;
    reached.set(spec, { how: "edited", cards: [] });
  }
  for (const [spec, decks] of fixtureSpecs(fixtures, every.filter((name) => !smoke.includes(name)), world)) {
    if (reached.get(spec)?.how === "edited") continue;
    reached.set(spec, { how: "edited", cards: [], decks });
  }
  for (const [spec, entries] of mapped) {
    if (!known.has(spec) || smoke.includes(spec) || NEVER_ADDED.includes(spec.slice(0, 2))) continue;
    if (reached.get(spec)?.how === "edited") continue;
    reached.set(spec, { how: "mapped", cards: entries });
  }
  const RANKS = { edited: 0, mapped: 1, names: 2, deals: 3 };
  const rank = (spec) => RANKS[reached.get(spec).how];
  const order = [...reached.keys()].sort((a, b) => rank(a) - rank(b) || specWeight(a) - specWeight(b) || (a < b ? -1 : 1));
  const overweight = order.filter((spec) => reached.get(spec).how === "edited" && specWeight(spec) > SMOKE_EXTRA_BUDGET_S);
  const heavy = new Set(overweight);
  const budget = SMOKE_EXTRA_BUDGET_S * count;
  const added = [];
  const left = [];
  let load = 0;
  for (const spec of order) {
    if (heavy.has(spec)) continue;
    if (left.length === 0 && load + specWeight(spec) <= budget) {
      added.push(spec);
      load += specWeight(spec);
    } else {
      left.push(spec);
    }
  }
  left.push(...overweight);
  return { specs: [...smoke, ...added], added, left, load, budget, reached };
}

/** `root` is e2e/. */
export function readWorld(root, ids) {
  const sources = {};
  for (const name of readdirSync(join(root, SPEC_DIR))) {
    if (name.endsWith(".cy.ts")) sources[name] = readFileSync(join(root, SPEC_DIR, name), "utf8");
  }
  const support = {};
  for (const name of readdirSync(join(root, SUPPORT_DIR))) {
    if (name.endsWith(".ts")) support[name] = readFileSync(join(root, SUPPORT_DIR, name), "utf8");
  }
  const decks = {};
  for (const name of readdirSync(join(root, DECK_DIR))) {
    if (!name.endsWith(".json")) continue;
    const deck = JSON.parse(readFileSync(join(root, DECK_DIR, name), "utf8"));
    decks[deck.id ?? name.slice(0, -".json".length)] = deck.cards;
  }
  const catalog = JSON.parse(readFileSync(join(root, "..", "crates/cards/catalog.json"), "utf8"));
  const names = Object.fromEntries(ids.filter((id) => catalog[id]?.name !== undefined).map((id) => [id, catalog[id].name]));
  return { sources, decks, names, support };
}

function log(line) {
  process.stderr.write(`smoke: ${line}\n`);
}

/** `jackioh changed-cards --json` from JACKIOH_BIN (default ../target/release/jackioh); undefined with no binary (a local run) or when it fails: the list then stays SMOKE. */
function changedCards(root) {
  const bin = process.env.JACKIOH_BIN ?? join(root, "..", JACKIOH_BIN);
  if (!existsSync(bin)) return undefined;
  try {
    const out = execFileSync(bin, ["changed-cards", "--json", "--root", join(root, "..")], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
      timeout: CHANGED_CARDS_TIMEOUT_MS,
    });
    const changed = JSON.parse(out);
    if (!Array.isArray(changed.ids) || !Array.isArray(changed.notes)) throw new Error("no ids and notes in its output");
    if (changed.specs !== undefined && !Array.isArray(changed.specs)) throw new Error("no ids and notes in its output");
    if (changed.fixtures !== undefined && !Array.isArray(changed.fixtures)) throw new Error("fixtures is no array");
    return changed;
  } catch (error) {
    log(`${bin} changed-cards failed (${error.message}); the list stays SMOKE`);
    return undefined;
  }
}

/** The specs among the paths a pull request `added` (#6014): the files directly in e2e/`dir` whose names end in `suffix`, by name. */
export function newSpecs(added, dir, suffix) {
  const prefix = `e2e/${dir}/`;
  return added
    .filter((path) => path.startsWith(prefix) && path.endsWith(suffix) && !path.slice(prefix.length).includes("/"))
    .map((path) => path.slice(prefix.length))
    .sort();
}

/** The paths the pull request changes (#6013), or with `only: "added"` the ones it adds (#6014): JACKIOH_CHANGED_PATHS (JACKIOH_ADDED_PATHS), one a line, else with JACKIOH_SMOKE_DIFF=1 the diff of `HEAD`, a pull request's merge commit, against its first parent (fetched alone when the clone is shallow), else undefined; null when that diff could not be read (#6344). */
function changedPaths(root, only = "changed") {
  const added = only === "added";
  const listed = added ? process.env.JACKIOH_ADDED_PATHS : process.env.JACKIOH_CHANGED_PATHS;
  if (listed !== undefined) return listed.split("\n").map((line) => line.trim()).filter((line) => line !== "");
  if (process.env.JACKIOH_SMOKE_DIFF !== "1") return undefined;
  const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  try {
    const parents = git("cat-file", "-p", "HEAD")
      .split("\n")
      .filter((line) => line.startsWith("parent "))
      .map((line) => line.slice("parent ".length));
    if (parents.length !== 2) {
      log("HEAD is no pull request's merge commit; SPEC_MAP adds nothing");
      return undefined;
    }
    try {
      git("cat-file", "-e", `${parents[0]}^{commit}`);
    } catch {
      git("fetch", "--no-tags", "--depth=1", "origin", parents[0]);
    }
    const filter = added ? ["--diff-filter=A"] : [];
    return git("diff", "--no-renames", "--name-only", ...filter, parents[0], "HEAD").split("\n").filter((line) => line !== "");
  } catch (error) {
    log(`could not read the pull request's diff (${error.message})`);
    return null;
  }
}

function logSelection(changed, { added, left, load, budget, reached }) {
  log(`${changed.ids.length} changed cards: ${changed.ids.join(", ")}`);
  if (changed.fixtures?.length > 0) log(`changed fixtures: ${changed.fixtures.join(", ")}`);
  for (const spec of added) {
    const { how, cards, decks } = reached.get(spec);
    const edited = decks === undefined ? "edited" : `edited (fixture ${decks.join(", ")})`;
    log(`+ ${spec} (${specWeight(spec)} s) ${how === "edited" ? edited : `${how} ${cards.join(", ")}`}`);
  }
  log(`${added.length} extra specs, ${load} of ${budget} s (${SMOKE_EXTRA_BUDGET_S} s a shard)`);
  if (left.length > 0) log(`left to the daily run: ${left.join(", ")}`);
  const leftEdited = left.filter((spec) => reached.get(spec)?.how === "edited");
  if (leftEdited.length > 0) {
    log(`edited specs left to the daily run (${leftEdited.join(", ")}): prove one on a branch with the ci.yml e2e: all dispatch`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  if (args[0] === "--component-changed") {
    if (args.length !== 1) {
      process.stderr.write("usage: node scripts/shard-specs.mjs --component-changed\n");
      process.exit(2);
    }
    const every = readdirSync(join(root, COMPONENT_DIR)).filter((name) => name.endsWith(".cy.tsx"));
    const read = changedPaths(root);
    // In CI an unread diff must not pass as a pull request that changes nothing a component spec covers.
    if (read === null && process.env.JACKIOH_SMOKE_DIFF === "1") {
      process.stderr.write("could not read which paths the pull request changes\n");
      process.exit(1);
    }
    const paths = read ?? [];
    const { specs, left, load, budget } = componentSelection(every, paths, mappedSpecs(readSpecMap(root).component, paths));
    log(`component specs the change edits or SPEC_MAP lists for it: ${specs.join(", ") || "none"} (${load} of ${budget} s)`);
    if (left.length > 0) log(`left to the daily run: ${left.join(", ")}`);
    process.stdout.write(specs.map((spec) => `${COMPONENT_DIR}/${spec}`).join(","));
    process.exit(0);
  }
  if (args[0] === "--new" || args[0] === "--component-new") {
    if (args.length !== 1) {
      process.stderr.write(`usage: node scripts/shard-specs.mjs ${args[0]}\n`);
      process.exit(2);
    }
    const [dir, suffix] = args[0] === "--new" ? [SPEC_DIR, ".cy.ts"] : [COMPONENT_DIR, ".cy.tsx"];
    const added = changedPaths(root, "added");
    // In CI an unread diff must not pass as a pull request that adds no spec.
    if ((added === undefined || added === null) && process.env.JACKIOH_SMOKE_DIFF === "1") {
      process.stderr.write("could not read which specs the pull request adds\n");
      process.exit(1);
    }
    const specs = newSpecs(added ?? [], dir, suffix);
    log(`specs the pull request adds under ${dir}: ${specs.join(", ") || "none"}`);
    process.stdout.write(specs.map((spec) => `${dir}/${spec}`).join(","));
    process.exit(0);
  }
  const smoke = args[0] === "--smoke";
  const component = args[0] === "--component";
  const flagged = smoke || component;
  const k = Number(args[flagged ? 1 : 0]);
  const count = Number(args[flagged ? 2 : 1]);
  if (args.length !== (flagged ? 3 : 2) || !Number.isInteger(k) || !Number.isInteger(count) || k < 1 || k > count) {
    process.stderr.write("usage: node scripts/shard-specs.mjs [--smoke | --component] <k> <K>, 1 <= k <= K\n");
    process.exit(2);
  }
  const dir = component ? COMPONENT_DIR : SPEC_DIR;
  const every = readdirSync(join(root, dir)).filter((name) => name.endsWith(component ? ".cy.tsx" : ".cy.ts"));
  let specs = every;
  if (smoke) {
    try {
      specs = smokeSpecs(every);
    } catch (error) {
      process.stderr.write(`${error.message}; update SMOKE in scripts/shard-specs.mjs\n`);
      process.exit(1);
    }
    const changed = changedCards(root);
    const specsEdited = Array.isArray(changed?.specs) ? changed.specs : [];
    const fixturesEdited = Array.isArray(changed?.fixtures) ? changed.fixtures : [];
    const paths = changedPaths(root);
    const mapped = paths === undefined || paths === null ? new Map() : mappedSpecs(readSpecMap(root).e2e, paths);
    const ids = changed?.ids ?? [];
    if (ids.length > 0 || specsEdited.length > 0 || fixturesEdited.length > 0 || mapped.size > 0) {
      const selection = smokeSelection(every, ids, specsEdited, count, readWorld(root, ids), fixturesEdited, mapped);
      specs = selection.specs;
      logSelection({ ids, fixtures: fixturesEdited }, selection);
    } else if (changed !== undefined) {
      const why = changed.warning ? [...changed.notes, changed.warning] : changed.notes;
      log(`no changed cards${why.map((note) => `; ${note}`).join("")}`);
    }
  }
  const picked = component ? shardSpecs(specs, k, count, componentWeight) : shardSpecs(specs, k, count);
  if (picked.length === 0) {
    process.stderr.write(`shard ${k}/${count} has no specs; lower the shard count\n`);
    process.exit(1);
  }
  process.stdout.write(picked.map((spec) => `${dir}/${spec}`).join(","));
}
