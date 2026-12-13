// Pre-flight for e2e/fixtures/decks/*.json: the checks the engine's `validateDeck` would make
// (SPEC §9.4 L2/L3/L6, DECK_SIZE and LIBRARY_CAP read off the engine's generated config,
// MAX_COPIES = 1, no Token cards, no card only a rule makes: RULE_MADE_DEF_IDS, read off the same
// generated config, R674/R1857001), run without a browser or a built client so a bad fixture is
// caught before the suite ever starts. e2e's `typecheck` runs it too, so CI's web job does on every
// pull request it runs for (#2049). Its `spec` field must name a real file of cypress/e2e (with or
// without the `.cy.ts` suffix): existence, not quotation, is what is held. And since #6702 the deck
// must also be quoted by at least one spec or support file — the same quotation `shard-specs.mjs`'s
// smoke selection reads, shared here by importing its `fixtureSpecs` so the two can never disagree
// about what "quoted" means — unless the fixture is marked `"base": true` with its `description`
// saying what it is a base for: a deck kept on purpose as a building block that no spec deals.
//
// A fixture may carry a `handicap` (R180), the seat's resources when a scenario needs other than
// SPEC's own (spec 25: a 5-card library, a 9-card opening hand, a 60-card library). It is checked as
// the engine's `validateHandicap` checks one — five non-negative integers, 1 <= deckSize <=
// LIBRARY_CAP (R184) and an optional positive heroHealth (R290) — and L2 is then its deckSize.
//
//   pnpm --dir e2e check:fixtures
//   node e2e/scripts/check-fixtures.mjs [decks-dir]   # a directory of fixtures to check instead

import { readFileSync, readdirSync, existsSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { isFixtureDeckableDef } from "./fixture-deckable.mjs";
import { fixtureSpecs } from "./shard-specs.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const decksDir = process.argv[2] === undefined ? path.join(here, "..", "fixtures", "decks") : path.resolve(process.argv[2]);
const catalogPath = path.join(here, "..", "..", "crates", "cards", "catalog.json");
const engineConfigPath = path.join(here, "..", "..", "apps", "web", "src", "wire", "engineConfig.ts");
const specsDir = path.join(here, "..", "cypress", "e2e");
const supportDir = path.join(here, "..", "support");

const engineConfig = readFileSync(engineConfigPath, "utf8");

/**
 * One of the constants `crates/engine/tests/export_config.rs` generates (CLAUDE.md rule 9), read
 * rather than restated: this script is plain Node and cannot import TypeScript, so it reads the line.
 */
function engineConstant(name) {
  const value = Number(new RegExp(`^export const ${name} = (\\d+);$`, "m").exec(engineConfig)?.[1]);
  if (!Number.isInteger(value)) {
    console.error(`no "export const ${name} = <n>;" line in ${engineConfigPath}`);
    process.exit(1);
  }
  return value;
}

/** A generated constant holding a list of strings, read like `engineConstant`; an empty list fails too. */
function engineStringList(name) {
  const line = new RegExp(`^export const ${name}:[^=]*= (\\[.*\\]);$`, "m").exec(engineConfig)?.[1];
  let value;
  try {
    value = line === undefined ? undefined : JSON.parse(line);
  } catch {
    value = undefined;
  }
  if (!Array.isArray(value) || value.length === 0 || !value.every((item) => typeof item === "string")) {
    console.error(`no "export const ${name}: ... = [...];" line in ${engineConfigPath}`);
    process.exit(1);
  }
  return value;
}

/** §2.6 L2. */
const DECK_SIZE = engineConstant("DECK_SIZE");
/** R80: a library holds at most this many cards, so no handicap deck is larger (R184). */
const LIBRARY_CAP = engineConstant("LIBRARY_CAP");
/** R674/R1857001: the cards only a rule makes, which no deck holds. */
const RULE_MADE_DEF_IDS = engineStringList("RULE_MADE_DEF_IDS");
/** R380/R1420: the sets a pool naming no set draws from. */
const SHIPPED_SETS = engineStringList("SHIPPED_SETS");
const HANDICAP_FIELDS = ["deckSize", "manaBonus", "manaCap", "extraOpeningCards", "extraDrawsPerTurn"];

const isCount = (value) => Number.isInteger(value) && value >= 0;

/** The problems with a fixture's `handicap`, as `validateHandicap` would name them. */
function handicapProblems(handicap, where) {
  if (typeof handicap !== "object" || handicap === null || Array.isArray(handicap)) {
    return [`${where}: "handicap" must be an object (R180)`];
  }
  const out = [];
  for (const field of HANDICAP_FIELDS) {
    if (!isCount(handicap[field])) out.push(`${where}: handicap.${field} must be a non-negative integer (R180)`);
  }
  if (isCount(handicap.deckSize) && (handicap.deckSize < 1 || handicap.deckSize > LIBRARY_CAP)) {
    out.push(`${where}: handicap.deckSize must be between 1 and ${LIBRARY_CAP} (R184), got ${handicap.deckSize}`);
  }
  if (handicap.heroHealth !== undefined && !(isCount(handicap.heroHealth) && handicap.heroHealth >= 1)) {
    out.push(`${where}: handicap.heroHealth must be a positive integer (R290)`);
  }
  const known = new Set([...HANDICAP_FIELDS, "heroHealth"]);
  for (const key of Object.keys(handicap)) {
    if (!known.has(key)) out.push(`${where}: handicap.${key} is not a handicap field (R180)`);
  }
  return out;
}

if (!existsSync(decksDir)) {
  console.error(`no fixture decks at ${decksDir}`);
  process.exit(1);
}

if (!existsSync(specsDir)) {
  console.error(`no specs at ${specsDir}`);
  process.exit(1);
}
const specFiles = new Set(readdirSync(specsDir).filter((name) => name.endsWith(".cy.ts")));

/**
 * The decks at least one spec quotes (#6702), read with the smoke selection's own
 * `fixtureSpecs` so "quoted" means the same here as in `--smoke`. Spec and support sources
 * always come from the repo's `cypress/e2e` and `support` dirs, even when a scratch decks
 * dir is passed: a fixture's own `spec` field never counts as quotation.
 */
function quotedDeckKeys(fixtures) {
  const sources = {};
  for (const name of specFiles) sources[name] = readFileSync(path.join(specsDir, name), "utf8");
  const support = {};
  if (existsSync(supportDir)) {
    for (const name of readdirSync(supportDir).filter((name) => name.endsWith(".ts"))) {
      support[name] = readFileSync(path.join(supportDir, name), "utf8");
    }
  }
  const quoted = new Set();
  for (const decks of fixtureSpecs(fixtures, [...specFiles], { sources, support }).values()) {
    for (const key of decks) quoted.add(key);
  }
  return quoted;
}

let catalog = null;
if (existsSync(catalogPath)) {
  catalog = JSON.parse(readFileSync(catalogPath, "utf8"));
} else {
  console.warn("crates/cards/catalog.json is missing: skipping the id checks.");
}

const problems = [];
const files = readdirSync(decksDir).filter((name) => name.endsWith(".json")).sort();
const quoted = quotedDeckKeys(files);

for (const file of files) {
  const id = file.replace(/\.json$/, "");
  const where = `decks/${file}`;
  let deck;
  try {
    deck = JSON.parse(readFileSync(path.join(decksDir, file), "utf8"));
  } catch (error) {
    problems.push(`${where}: not valid JSON (${error.message})`);
    continue;
  }

  if (deck.id !== id) problems.push(`${where}: "id" is "${deck.id}", expected "${id}"`);
  if (typeof deck.spec !== "string" || deck.spec.length === 0) problems.push(`${where}: missing "spec"`);
  else if (!specFiles.has(deck.spec) && !specFiles.has(`${deck.spec}.cy.ts`)) {
    problems.push(`${where}: unknown spec "${deck.spec}"`);
  }
  if (typeof deck.description !== "string" || deck.description.length === 0) {
    problems.push(`${where}: missing "description" (say why these cards)`);
  }
  if ("base" in deck && deck.base !== true) {
    problems.push(`${where}: "base" must be true when present (it marks a deck kept on purpose as a building block no spec deals)`);
  } else if (deck.base !== true && !quoted.has(id)) {
    problems.push(
      `${where}: no spec or support file quotes "${id}" (quote it from its spec, or mark it "base": true with a description saying what it is a base for)`,
    );
  }
  if (!Array.isArray(deck.cards)) {
    problems.push(`${where}: "cards" must be an array`);
    continue;
  }

  let size = DECK_SIZE;
  let sized = true;
  if (deck.handicap !== undefined) {
    const wrong = handicapProblems(deck.handicap, where);
    problems.push(...wrong);
    // A handicap that is itself wrong names no deck size to hold the cards to.
    if (wrong.length === 0) size = deck.handicap.deckSize;
    else sized = false;
  }
  if (sized && deck.cards.length !== size) {
    problems.push(
      deck.handicap === undefined
        ? `${where}: ${deck.cards.length} cards, DECK_SIZE is ${DECK_SIZE} (L2)`
        : `${where}: ${deck.cards.length} cards, its handicap's deckSize is ${size} (R184)`,
    );
  }
  const seen = new Set();
  for (const card of deck.cards) {
    if (seen.has(card)) problems.push(`${where}: "${card}" appears twice (L3, MAX_COPIES = 1)`);
    seen.add(card);
    if (catalog === null) continue;
    const def = catalog[card];
    if (def === undefined) {
      problems.push(`${where}: "${card}" is not in the catalog (L6)`);
      continue;
    }
    // The deck gate lives in `./fixture-deckable.mjs` (#6900): the predicate below decides, so the
    // pre-flight cannot drift from `e2e/support/deckable.ts` without the web test failing. The branch
    // inside only picks the message for a refusal the predicate already decided, and proves identical
    // to the old two branches case by case: a Token-ish row takes the first message exactly as before,
    // and any other refused row is rule-made, so it takes the second.
    const fixtureRow = { id: card, token: def.token, tags: def.tags ?? [] };
    if (!isFixtureDeckableDef(fixtureRow, RULE_MADE_DEF_IDS)) {
      if (fixtureRow.token === true || fixtureRow.tags.includes("Token")) {
        problems.push(`${where}: "${card}" (${def.name}) is a Token card (L3)`);
      } else {
        problems.push(`${where}: "${card}" (${def.name}) is made only by a rule and no deck holds it (L3, R674, R1857001)`);
      }
    }
  }
}

// #6944: the e2e card-id prefixes are held to the catalog's shipped deckable sets. The
// leak detector's CATALOG_ID (`e2e/support/playthrough.ts`) and spec 19's dealt-hand
// assertion spell out the same set prefixes by hand; both were hand-edited on past set
// releases, and a missed site either fails loudly (the dealt assertion) or silently stops
// flagging the new set's ids (the leak detector). The expected set is the sorted unique
// id segments (text before the first `-`) of catalog entries whose `set` shipped
// (R380/R1420) and that pass the fixture deck gate (§2.6 L3, via `./fixture-deckable.mjs`,
// refusing RULE_MADE_DEF_IDS per R5497000/R1857001). Compared as sets, not ordered
// strings: alternation order in the literals is hand-kept and must not fail the hold.
// Only membership is held; neither regex's shape is touched, so `-\d{3}$` keeps refusing
// `stinkyscape-t-dormant-starship` on a dealt hand while CATALOG_ID's `t-` branch keeps
// flagging it in log text.
if (catalog !== null) {
  const shippedDeckableSegments = () => {
    const segments = new Set();
    for (const [id, def] of Object.entries(catalog)) {
      if (!SHIPPED_SETS.includes(def.set)) continue;
      const row = { id, token: def.token, tags: def.tags ?? [] };
      if (!isFixtureDeckableDef(row, RULE_MADE_DEF_IDS)) continue;
      segments.add(id.split("-")[0]);
    }
    return [...segments].sort();
  };

  // The first `(?:…)` group on CATALOG_ID's line is the prefix alternation; the groups
  // after it (`(?:t-)?`, `(?:-…)?`) hold the id's shape, which this hold never compares.
  const playthroughPath = path.join(supportDir, "playthrough.ts");
  let playthroughAlternation = null;
  if (existsSync(playthroughPath)) {
    const line = readFileSync(playthroughPath, "utf8")
      .split("\n")
      .find((candidate) => candidate.includes("CATALOG_ID = /"));
    playthroughAlternation = line?.match(/\(\?:([^)]+)\)/)?.[1] ?? null;
  }

  // Spec 19's dealt-hand shape `/^(…)-\d{3}$/`: the hold reads the alternation only, so a
  // shape change fails naming the file instead of silently comparing the wrong thing.
  const queueSpecPath = path.join(specsDir, "19-queue-modes-and-series.cy.ts");
  let queueAlternation = null;
  if (existsSync(queueSpecPath)) {
    queueAlternation = /\/\^\(([^)]+)\)-\\d\{3\}\$\//.exec(readFileSync(queueSpecPath, "utf8"))?.[1] ?? null;
  }

  const expected = shippedDeckableSegments();
  for (const [label, alternation] of [
    ["e2e/support/playthrough.ts", playthroughAlternation],
    ["e2e/cypress/e2e/19-queue-modes-and-series.cy.ts", queueAlternation],
  ]) {
    if (alternation === null) {
      problems.push(`${label}: could not find the held card-id prefix alternation (update the #6944 extraction in e2e/scripts/check-fixtures.mjs alongside the new shape)`);
      continue;
    }
    const held = [...new Set(alternation.split("|"))].sort();
    if (held.join("|") !== expected.join("|")) {
      problems.push(
        `${label}: held card-id prefixes (${held.join("|")}) differ from the catalog's shipped deckable segments (${expected.join("|")}): update the alternation (SPEC R380/R1420, §2.6 L3)`,
      );
    }
  }
}

if (files.length === 0) problems.push("no deck fixtures found");

if (problems.length > 0) {
  console.error(`${problems.length} problem(s) in e2e/fixtures/decks:`);
  for (const problem of problems) console.error(`  ${problem}`);
  process.exit(1);
}

console.log(`${files.length} deck fixture(s) OK`);
