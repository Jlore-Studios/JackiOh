// Pre-flight for e2e/fixtures/decks/*.json: the checks the engine's `validateDeck` would make
// (SPEC §9.4 L2/L3/L6, DECK_SIZE, LIBRARY_CAP and MAX_COPIES read off the engine's generated config,
// no Token cards, no card only a rule makes: RULE_MADE_DEF_IDS, read off the same
// generated config, R674/R1857001), run without a browser or a built client so a bad fixture is
// caught before the suite ever starts. e2e's `typecheck` runs it too, so CI's web job does on every
// pull request it runs for (#2049). Its `spec` field must name a real file of cypress/e2e (with or
// without the `.cy.ts` suffix), and since #7662 that owner must itself quote the deck: existence
// alone let ownership point at a spec that never deals it. And since #6702 the deck
// must also be quoted by at least one spec or support file — the same quotation `shard-specs.mjs`'s
// smoke selection reads, shared here by importing its `fixtureSpecs` so the two can never disagree
// about what "quoted" means — unless the fixture is marked `"base": true` with its `description`
// saying what it is a base for: a deck kept on purpose as a building block that no spec deals.
// And since #7730 the reverse: a spec or support file quoting a deck key with no fixture file
// fails too, naming the spec and the key (`decks/<key>.json` paths anywhere, key-shaped quoted
// literals inside `seedGame(...)`/`asDeck(...)` argument lists — bare words elsewhere, and the
// `seed:`/`preview:` values inside a `seedGame` list, never count, since seeds share the shape).
// And since #7843 the two turn-cap pairs (`08-do-nothing-a`/`-b` and their `08-reserves-a`/`-b`) are
// held to each other: a reserves deck must equal its base deck but for the two swaps its description
// documents (`PAIR_SWAPS`), so a one-sided edit fails here on the pull request, not in spec 08's daily run.
//
// A fixture may carry a `handicap` (R180), the seat's resources when a scenario needs other than
// SPEC's own (spec 25: a 5-card library, a 9-card opening hand, a 60-card library). It is checked as
// the engine's `validateHandicap` checks one: the fields and their kinds read off the engine's generated
// `Handicap` type (a later field flows through with no paired edit; an unknown key still fails as not a
// handicap field), the required counters non-negative integers, 1 <= deckSize <= LIBRARY_CAP (R184),
// heroHealth and deckCopies positive integers (R290, R2433001), heroArmor and fewerOpeningCards
// non-negative integers (R2922000, R3582000), drawEvery at least DRAW_EVERY_TURN (R3582000), heroFloor
// between 1 and the hero's starting health (R2201000) and poolHold/tutorialCardsOnly booleans
// (R2201001, R2533000) — and L2 is then its deckSize, its deckCopies the copy limit (§2.6 L3, R2433001).
//
//   pnpm --dir e2e check:fixtures
//   node e2e/scripts/check-fixtures.mjs [decks-dir]   # a directory of fixtures to check instead
// (`JACKIOH_CHECK_FIXTURES_SPECS_DIR` and `JACKIOH_CHECK_FIXTURES_SUPPORT_DIR` override the
// spec and support dirs the same way, for tests planting scratch specs; unset, both stay the
// repo's own dirs and the run is unchanged)

import { readFileSync, readdirSync, existsSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { isFixtureDeckableDef } from "./fixture-deckable.mjs";
import { BEGIN_MARKER, catalogSegments, END_MARKER } from "./refresh-e2e-prefixes.mjs";
import { fixtureSpecs, namesDeck } from "./shard-specs.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const decksDir = process.argv[2] === undefined ? path.join(here, "..", "fixtures", "decks") : path.resolve(process.argv[2]);
const catalogPath = path.join(here, "..", "..", "crates", "cards", "catalog.json");
const engineConfigPath = path.join(here, "..", "..", "apps", "web", "src", "wire", "engineConfig.ts");
const specsDir =
  process.env.JACKIOH_CHECK_FIXTURES_SPECS_DIR === undefined
    ? path.join(here, "..", "cypress", "e2e")
    : path.resolve(process.env.JACKIOH_CHECK_FIXTURES_SPECS_DIR);
const supportDir =
  process.env.JACKIOH_CHECK_FIXTURES_SUPPORT_DIR === undefined
    ? path.join(here, "..", "support")
    : path.resolve(process.env.JACKIOH_CHECK_FIXTURES_SUPPORT_DIR);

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
/** R3582000: the default and least `drawEvery`: every turn. */
const DRAW_EVERY_TURN = engineConstant("DRAW_EVERY_TURN");
/** §2: the health a seat's hero starts with when its handicap names none (R290). */
const HERO_HEALTH = engineConstant("HERO_HEALTH");
/** §2.6 L3: the copies of a card a deck holds when its handicap names none (R2433001). */
const MAX_COPIES = engineConstant("MAX_COPIES");

/**
 * The handicap's fields, derived from the engine's generated `Handicap` type rather than
 * restated, so a later field flows through with no paired edit here. Each line is
 * `name: kind,` or `name?: kind,`; required keys are those without `?`. An empty parse fails
 * loud, naming the file, rather than accepting every key or refusing every handicap.
 */
const handicapPath = path.join(here, "..", "..", "apps", "web", "src", "wire", "generated", "Handicap.ts");
const handicapSource = readFileSync(handicapPath, "utf8");
const HANDICAP_KINDS = new Map();
const HANDICAP_REQUIRED = new Set();
for (const match of handicapSource.matchAll(/^(\w+)(\?)?: (number|boolean),/gm)) {
  HANDICAP_KINDS.set(match[1], match[3]);
  if (match[2] === undefined) HANDICAP_REQUIRED.add(match[1]);
}
if (HANDICAP_KINDS.size === 0 || !HANDICAP_REQUIRED.has("deckSize")) {
  console.error(`no handicap fields parsed from ${handicapPath}`);
  process.exit(1);
}

/** The handicap fields with a range rule mirrored below; any other derived field keeps its type check. */
const HANDICAP_RULED_FIELDS = new Set([
  ...HANDICAP_REQUIRED,
  "heroHealth",
  "deckCopies",
  "heroArmor",
  "fewerOpeningCards",
  "drawEvery",
  "heroFloor",
  "poolHold",
  "tutorialCardsOnly",
]);

const isCount = (value) => Number.isInteger(value) && value >= 0;
const isPositiveInt = (value) => Number.isInteger(value) && value >= 1;

/** The problems with a fixture's `handicap`, as `validateHandicap` would name them. */
function handicapProblems(handicap, where) {
  if (typeof handicap !== "object" || handicap === null || Array.isArray(handicap)) {
    return [`${where}: "handicap" must be an object (R180)`];
  }
  const out = [];
  for (const field of HANDICAP_REQUIRED) {
    if (!isCount(handicap[field])) {
      out.push(`${where}: handicap.${field} must be a non-negative integer (R180), got ${handicap[field]}`);
    }
  }
  if (isCount(handicap.deckSize) && (handicap.deckSize < 1 || handicap.deckSize > LIBRARY_CAP)) {
    out.push(`${where}: handicap.deckSize must be between 1 and ${LIBRARY_CAP} (R184), got ${handicap.deckSize}`);
  }
  // R290: like the engine, the hero's health is read before the floor that depends on it.
  const heroHealthValid = handicap.heroHealth === undefined || isPositiveInt(handicap.heroHealth);
  if (!heroHealthValid) {
    out.push(`${where}: handicap.heroHealth must be a positive integer (R290), got ${handicap.heroHealth}`);
  }
  if (handicap.deckCopies !== undefined && !isPositiveInt(handicap.deckCopies)) {
    out.push(`${where}: handicap.deckCopies must be a positive integer (R2433001), got ${handicap.deckCopies}`);
  }
  if (handicap.heroArmor !== undefined && !isCount(handicap.heroArmor)) {
    out.push(
      `${where}: handicap.heroArmor must be a non-negative integer (R2922000), got ${handicap.heroArmor}`,
    );
  }
  if (handicap.fewerOpeningCards !== undefined && !isCount(handicap.fewerOpeningCards)) {
    out.push(
      `${where}: handicap.fewerOpeningCards must be a non-negative integer (R3582000), got ${handicap.fewerOpeningCards}`,
    );
  }
  if (
    handicap.drawEvery !== undefined &&
    !(Number.isInteger(handicap.drawEvery) && handicap.drawEvery >= DRAW_EVERY_TURN)
  ) {
    out.push(`${where}: handicap.drawEvery must be a positive integer (R3582000), got ${handicap.drawEvery}`);
  }
  // R2201000: the floor sits at or under the hero's starting health — its handicap's heroHealth when
  // valid and given, else HERO_HEALTH. An invalid heroHealth already reported above, so one mistake
  // reports once: the floor is then held to 1 alone.
  if (handicap.heroFloor !== undefined) {
    const start = heroHealthValid && handicap.heroHealth !== undefined ? handicap.heroHealth : HERO_HEALTH;
    if (
      !Number.isInteger(handicap.heroFloor) ||
      handicap.heroFloor < 1 ||
      (heroHealthValid && handicap.heroFloor > start)
    ) {
      out.push(
        `${where}: handicap.heroFloor must be between 1 and the hero's starting health ${start} (R2201000), got ${handicap.heroFloor}`,
      );
    }
  }
  // R2201001, R2533000: the engine's type is `bool`, so a non-boolean never deserializes.
  if (handicap.poolHold !== undefined && typeof handicap.poolHold !== "boolean") {
    out.push(`${where}: handicap.poolHold must be a boolean (R2201001), got ${handicap.poolHold}`);
  }
  if (handicap.tutorialCardsOnly !== undefined && typeof handicap.tutorialCardsOnly !== "boolean") {
    out.push(`${where}: handicap.tutorialCardsOnly must be a boolean (R2533000), got ${handicap.tutorialCardsOnly}`);
  }
  // A later derived field with no mirrored range rule keeps its type enforced, as the engine's
  // deserialization enforces it; `null` is invalid for every optional field, whose type is `T | undefined`.
  for (const [field, kind] of HANDICAP_KINDS) {
    if (HANDICAP_RULED_FIELDS.has(field) || handicap[field] === undefined) continue;
    const ok = kind === "boolean" ? typeof handicap[field] === "boolean" : Number.isInteger(handicap[field]);
    if (!ok) {
      out.push(
        kind === "boolean"
          ? `${where}: handicap.${field} must be a boolean (R180), got ${handicap[field]}`
          : `${where}: handicap.${field} must be an integer (R180), got ${handicap[field]}`,
      );
    }
  }
  for (const key of Object.keys(handicap)) {
    if (!HANDICAP_KINDS.has(key)) out.push(`${where}: handicap.${key} is not a handicap field (R180)`);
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
  const quoters = new Map();
  for (const [spec, decks] of fixtureSpecs(fixtures, [...specFiles], { sources, support })) {
    for (const key of decks) {
      quoted.add(key);
      if (!quoters.has(key)) quoters.set(key, []);
      quoters.get(key).push(spec);
    }
  }
  return { quoted, quoters };
}

let catalog = null;
if (existsSync(catalogPath)) {
  catalog = JSON.parse(readFileSync(catalogPath, "utf8"));
} else {
  console.warn("crates/cards/catalog.json is missing: skipping the id checks.");
}

/**
 * #7843: each turn-cap reserves deck (the one spec 08 deals) and the base deck it derives from. Spec 08
 * weighs more than a smoke shard's budget (`shard-specs.mjs`), so it only runs daily; this pairing is
 * the per-pull-request guard. Only the 08 pairs keep a base pair today.
 */
const DECK_PAIRS = [
  { base: "08-do-nothing-a", derived: "08-reserves-a" },
  { base: "08-do-nothing-b", derived: "08-reserves-b" },
];
/**
 * The two swaps a derived deck makes from its base, as its description documents: #100 Ceaseless Void
 * for #75 Infinite Reserves for R389's 60-turn cap (R2368000), and #26 Glowy Jelly Bean for #16 Hit Job
 * since #4665 made it Tradable and Flashback, which would keep R82 from ending a turn.
 */
const PAIR_SWAPS = [
  ["core-026", "core-016"],
  ["core-100", "core-075"],
];

const problems = [];
/** The parsed decks with a `cards` array, by id, for the pairing pass below. */
const decksById = new Map();
const files = readdirSync(decksDir).filter((name) => name.endsWith(".json")).sort();
const { quoted, quoters } = quotedDeckKeys(files);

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
  if (deck.base !== true && typeof deck.spec === "string" && deck.spec.length > 0) {
    const owner = specFiles.has(deck.spec) ? deck.spec : `${deck.spec}.cy.ts`;
    if (specFiles.has(owner)) {
      const quoting = [...(quoters.get(id) ?? [])].sort();
      if (!quoting.includes(owner)) {
        problems.push(
          `${where}: "spec" names ${deck.spec}, which never quotes "${id}" (quoted by: ${quoting.join(", ") || "none"})`,
        );
      }
    }
  }
  if (!Array.isArray(deck.cards)) {
    problems.push(`${where}: "cards" must be an array`);
    continue;
  }
  decksById.set(id, deck);

  let size = DECK_SIZE;
  let sized = true;
  let copies = MAX_COPIES;
  if (deck.handicap !== undefined) {
    const wrong = handicapProblems(deck.handicap, where);
    problems.push(...wrong);
    // A handicap that is itself wrong names no deck size to hold the cards to.
    if (wrong.length === 0) {
      size = deck.handicap.deckSize;
      // R2433001: a valid handicap's deckCopies is the copy limit the loop below holds to.
      if (deck.handicap.deckCopies !== undefined) copies = deck.handicap.deckCopies;
    } else sized = false;
  }
  if (sized && deck.cards.length !== size) {
    problems.push(
      deck.handicap === undefined
        ? `${where}: ${deck.cards.length} cards, DECK_SIZE is ${DECK_SIZE} (L2)`
        : `${where}: ${deck.cards.length} cards, its handicap's deckSize is ${size} (R184)`,
    );
  }
  // R2433001: past the seat's copy limit a card refuses, as `too_many_copies` refuses it.
  const counts = new Map();
  for (const card of deck.cards) {
    const held = (counts.get(card) ?? 0) + 1;
    counts.set(card, held);
    if (held > copies) {
      if (copies <= MAX_COPIES) {
        problems.push(`${where}: "${card}" appears twice; no duplicate card ids (§2.6 L3)`);
      } else {
        problems.push(
          `${where}: "${card}" appears more than ${copies} times; its handicap allows ${copies} copies of a card (§2.6 L3, R2433001)`,
        );
      }
    }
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

/**
 * #7843: every pair with a file in this dir holds its derived deck to its base deck's cards but for
 * `PAIR_SWAPS`, as sets (order is free). A pair with one file missing fails naming it; a dir holding
 * neither file (every scratch dir but the pairing's own) is left alone, and a file already reported as
 * unreadable or cardless above is not reported again. Both directions are named, so a base edited
 * without its derived deck and the reverse fail alike.
 */
for (const { base, derived } of DECK_PAIRS) {
  const present = [base, derived].filter((id) => files.includes(`${id}.json`));
  if (present.length === 0) continue;
  if (present.length === 1) {
    const absent = present[0] === base ? derived : base;
    problems.push(`decks/${present[0]}.json: its paired deck decks/${absent}.json is missing (#7843)`);
    continue;
  }
  const baseDeck = decksById.get(base);
  const derivedDeck = decksById.get(derived);
  if (baseDeck === undefined || derivedDeck === undefined) continue;
  const expected = new Set(baseDeck.cards);
  const lacking = [];
  for (const [out, into] of PAIR_SWAPS) {
    if (expected.delete(out)) expected.add(into);
    else lacking.push(out);
  }
  const held = new Set(derivedDeck.cards);
  const missing = [...expected].filter((card) => !held.has(card)).sort();
  const unexpected = [...held].filter((card) => !expected.has(card)).sort();
  const swaps = PAIR_SWAPS.map(([out, into]) => `${out} to ${into}`).join(", ");
  const detail = [
    lacking.length === 0 ? "" : `decks/${base}.json lacks ${lacking.join(", ")}, which the swaps replace`,
    missing.length === 0 ? "" : `decks/${derived}.json lacks ${missing.join(", ")}`,
    unexpected.length === 0 ? "" : `decks/${derived}.json holds ${unexpected.join(", ")} beyond the swaps`,
  ].filter((part) => part !== "");
  if (detail.length > 0) {
    problems.push(
      `decks/${derived}.json differs from decks/${base}.json beyond the documented swaps (${swaps}; #7843, R389/R2368000, #4665, R82): ${detail.join("; ")}`,
    );
  }
}

/**
 * #7730, the inverse of `quotedDeckKeys`: the deck keys a spec quotes that name no
 * fixture file (a misspelled `seedGame` id, a `cy.fixture("decks/nope.json")`), which
 * the file-side pass above cannot see and `cy.fixture` would only refuse at run time.
 * The extraction mirrors the two arms of `namesDeck` (shard-specs.mjs): `decks/<key>.json`
 * paths anywhere in a spec or support source, and key-shaped quoted literals inside
 * `seedGame(...)`/`asDeck(...)` argument lists. Bare words elsewhere stay out of scope:
 * seeds and spec slugs share the key shape. The `seed:`/`preview:` values inside a
 * `seedGame` list are excluded by name for the same reason (`seedFor("03-sheep-19")`).
 * Support sources count through the spec importing them, as `fixtureSpecs` resolves them
 * (its `importedSupport` mapping is repeated below); every spec file counts, including
 * the daily-only ones smoke selection skips, since a dangling reference still fails the
 * run. Each reported key is re-checked with the shared `namesDeck`, so the pass can never
 * name a reference the smoke selection would not count as quoted.
 */
function importedSupport(text, support) {
  const found = [];
  for (const match of text.matchAll(/from\s*["']\.\.\/\.\.\/support\/([\w.-]+?)(?:\.ts)?["']/g)) {
    const source = support[`${match[1]}.ts`];
    if (source !== undefined) found.push(source);
  }
  return found;
}

/** A deck key's shape: the spec number, the slug, the seat (`01-aggro-a`). */
const DECK_KEY_SHAPE = /^\d{2}-[A-Za-z0-9-]+$/;

/**
 * The argument-list spans of every `seedGame(...)`/`asDeck(...)` call in `text`, without
 * the parens. Strings and comments are skipped, so a paren inside one never opens, closes
 * or ends a span; an unclosed call contributes nothing.
 */
function callArgSpans(text) {
  const spans = [];
  for (const match of text.matchAll(/\b(?:seedGame|asDeck)\s*\(/g)) {
    let depth = 0;
    let quote = null;
    let lineComment = false;
    let blockComment = false;
    let escaped = false;
    const start = match.index + match[0].length - 1;
    let i = start;
    for (; i < text.length; i += 1) {
      const char = text[i];
      const next = text[i + 1];
      if (lineComment) {
        if (char === "\n") lineComment = false;
        continue;
      }
      if (blockComment) {
        if (char === "*" && next === "/") {
          blockComment = false;
          i += 1;
        }
        continue;
      }
      if (quote !== null) {
        if (escaped) escaped = false;
        else if (char === "\\") escaped = true;
        else if (char === quote) quote = null;
        continue;
      }
      if (char === "/" && next === "/") {
        lineComment = true;
        i += 1;
        continue;
      }
      if (char === "/" && next === "*") {
        blockComment = true;
        i += 1;
        continue;
      }
      if (char === '"' || char === "'" || char === "`") {
        quote = char;
        continue;
      }
      if (char === "(") depth += 1;
      else if (char === ")") {
        depth -= 1;
        if (depth === 0) {
          spans.push(text.slice(start + 1, i));
          break;
        }
      }
    }
  }
  return spans;
}

/**
 * `span` with its `seed:`/`preview:` values blanked, so a key-shaped seed never counts as
 * a deck. Each value runs to the next top-level comma (or the span's end), over balanced
 * brackets with strings skipped.
 */
function withoutSeedPreview(span) {
  const ranges = [];
  for (const match of span.matchAll(/(^|[^\w$])(seed|preview)\s*:/g)) {
    const keyAt = match.index + match[1].length;
    let i = match.index + match[0].length;
    while (i < span.length && /\s/.test(span[i])) i += 1;
    let depth = 0;
    let quote = null;
    let escaped = false;
    let j = i;
    for (; j < span.length; j += 1) {
      const char = span[j];
      if (quote !== null) {
        if (escaped) escaped = false;
        else if (char === "\\") escaped = true;
        else if (char === quote) quote = null;
        continue;
      }
      if (char === '"' || char === "'" || char === "`") {
        quote = char;
        continue;
      }
      if (char === "(" || char === "[" || char === "{") depth += 1;
      else if (char === ")" || char === "]" || char === "}") {
        if (depth === 0) break;
        depth -= 1;
      } else if (char === "," && depth === 0) break;
    }
    ranges.push([keyAt, j]);
  }
  let out = span;
  for (const [from, to] of ranges.sort((a, b) => b[0] - a[0])) out = out.slice(0, from) + out.slice(to);
  return out;
}

/** The deck keys `text` quotes through `namesDeck`'s two arms (see above). */
function quotedKeys(text) {
  const keys = new Set();
  for (const match of text.matchAll(/decks\/([A-Za-z0-9_-]+)\.json/g)) keys.add(match[1]);
  for (const span of callArgSpans(text)) {
    for (const match of withoutSeedPreview(span).matchAll(/["'`]([^"'`]*?)["'`]/g)) {
      if (DECK_KEY_SHAPE.test(match[1])) keys.add(match[1]);
    }
  }
  return keys;
}

{
  const have = new Set(files);
  const supportSources = {};
  if (existsSync(supportDir)) {
    for (const name of readdirSync(supportDir).filter((name) => name.endsWith(".ts"))) {
      supportSources[name] = readFileSync(path.join(supportDir, name), "utf8");
    }
  }
  for (const spec of [...specFiles].sort()) {
    const text = readFileSync(path.join(specsDir, spec), "utf8");
    const missing = new Set();
    for (const source of [text, ...importedSupport(text, supportSources)]) {
      for (const key of quotedKeys(source)) {
        if (!have.has(`${key}.json`) && namesDeck(source, key)) missing.add(key);
      }
    }
    for (const key of [...missing].sort()) {
      problems.push(`${spec} quotes decks/${key}.json, which is no fixture file`);
    }
  }
}

// #6969: the e2e card-id prefix lists are derived, not hand-kept. The leak detector's
// CATALOG_ID (`e2e/support/playthrough.ts`) holds a generated block (see
// `scripts/refresh-e2e-prefixes.mjs`): every id segment in the catalog, so a set
// release only reruns the script. Spec 19's dealt-hand assertion holds no alternation
// at all: it reads the catalog at run time and keeps the shipped deckable entries
// through the shared gate. The holds below fail when the catalog gains a segment the
// generated block lacks (rerun the script with no hand edit), when a hand-kept
// alternation creeps back into either check, when the rule-made Dormant Starship
// counts as dealt, and when token-style ids stop tripping the leak shape.
if (catalog !== null) {
  const HOLD = "derived card-id prefixes are fresh and no hand alternation remains";
  const playthroughPath = path.join(supportDir, "playthrough.ts");
  const queueSpecPath = path.join(specsDir, "19-queue-modes-and-series.cy.ts");
  const playthroughSource = existsSync(playthroughPath) ? readFileSync(playthroughPath, "utf8") : null;
  const queueSource = existsSync(queueSpecPath) ? readFileSync(queueSpecPath, "utf8") : null;

  // The generated block's CATALOG_ID line, between the refresh script's markers; the
  // groups after the first (`(?:t-)?`, `(?:-…)?`) hold the id's shape, which no hold compares.
  let playthroughAlternation = null;
  if (playthroughSource !== null) {
    const lines = playthroughSource.split("\n");
    const beginAt = lines.findIndex((line) => line.includes(BEGIN_MARKER));
    const endAt = lines.findIndex((line) => line.includes(END_MARKER));
    const block = beginAt !== -1 && beginAt < endAt ? lines.slice(beginAt + 1, endAt) : null;
    playthroughAlternation =
      block !== null && block.length === 1 ? block[0].match(/\(\?:([^)]+)\)/)?.[1] ?? null : null;
  }

  // Freshness, compared as sets: alternation order never fails the hold. A catalog with
  // a new segment fails here until the refresh script re-runs with no hand edit.
  const expectedSegments = catalogSegments(catalog);
  if (playthroughAlternation === null) {
    problems.push(
      `${HOLD}: e2e/support/playthrough.ts holds no single generated CATALOG_ID line between the refresh-e2e-prefixes markers (rerun node scripts/refresh-e2e-prefixes.mjs)`,
    );
  } else {
    const held = [...new Set(playthroughAlternation.split("|"))].sort();
    if (held.join("|") !== expectedSegments.join("|")) {
      problems.push(
        `${HOLD}: the generated prefixes (${held.join("|")}) differ from the catalog's id segments (${expectedSegments.join("|")}): rerun node scripts/refresh-e2e-prefixes.mjs with no hand edit (R380/R1420)`,
      );
    }
  }

  // No hand alternation remains: spec 19 keeps no `^(…)-\d{3}$` literal and filters
  // through the shared gate, while playthrough.ts carries the generated provenance marker.
  if (queueSource !== null) {
    if (/\/\^\([^)]*\)-\\d\{3\}\$\//.test(queueSource)) {
      problems.push(
        `${HOLD}: e2e/cypress/e2e/19-queue-modes-and-series.cy.ts keeps a hand-written dealt-id alternation: read the dealt ids off the catalog at run time instead (#6969)`,
      );
    }
    if (!queueSource.includes("isDeckableDef")) {
      problems.push(
        `${HOLD}: e2e/cypress/e2e/19-queue-modes-and-series.cy.ts filters the dealt ids through nothing shared: keep the isDeckableDef gate (§2.6 L3, R5497000)`,
      );
    }
  }
  if (playthroughSource === null || !playthroughSource.includes(BEGIN_MARKER)) {
    problems.push(
      `${HOLD}: e2e/support/playthrough.ts lost its generated provenance marker: restore the refresh-e2e-prefixes block instead of hand-keeping the prefixes (#6969)`,
    );
  }

  // The dealt derivation spec 19 runs: the catalog's shipped (R380/R1420) deckable
  // entries through the fixture half of the shared gate (§2.6 L3, refusing
  // RULE_MADE_DEF_IDS per R5497000/R1857001). Infinite Assault stays out: it ships
  // as SinglePlayer/HeldSinglePlayer (R4577000; SPEC §8.13, §16).
  const dealtIds = new Set(
    Object.entries(catalog)
      .filter(([id, def]) => SHIPPED_SETS.includes(def.set) && isFixtureDeckableDef({ id, token: def.token, tags: def.tags ?? [] }, RULE_MADE_DEF_IDS))
      .map(([id]) => id),
  );
  const STARSHIP = "stinkyscape-t-dormant-starship";
  if (dealtIds.has(STARSHIP)) {
    problems.push(
      `Dormant Starship is not dealt: ${STARSHIP} (R1857001, refused by R5497000 wherever a deck is checked) counts as a dealt id in the shipped deckable derivation`,
    );
  }
  if (!dealtIds.has("core-001")) {
    problems.push(`Dormant Starship is not dealt: the shipped deckable derivation holds no ordinary dealt id (core-001): it derives nothing`);
  }

  // The leak shape spec 19 no longer spells and playthrough.ts generates: token-style
  // ids still flag in player words (R1301/R280), including the rule-made Starship.
  if (playthroughAlternation !== null) {
    const leak = new RegExp(`\\b(?:${playthroughAlternation})-(?:t-)?[0-9a-z]+(?:-[0-9a-z]+)?\\b`);
    for (const id of [STARSHIP, "stinkyscapeplus-t-terminus-starship-ark-of-ashes"]) {
      if (!leak.test(`the log prints ${id} aloud`)) {
        problems.push(`token-style ids still trip the leak check: the leak shape no longer flags ${id} in player words (R1301/R280)`);
      }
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
