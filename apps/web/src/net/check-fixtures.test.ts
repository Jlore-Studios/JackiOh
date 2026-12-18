// e2e/scripts/check-fixtures.mjs: planted bad decks hold its refusal branches (#6785, #7147).
//
// The deck gate lives twice: `e2e/support/deckable.ts`'s `isDeckableDef`, which the browser
// checks share, and `e2e/scripts/fixture-deckable.mjs`'s `isFixtureDeckableDef`, which the pre-flight
// over `e2e/fixtures/decks` applies because plain Node cannot import the TypeScript. #6900 holds the
// two outcome-identical on every catalog entry. All 45 fixtures on disk are valid, so no refusal branch
// had ever fired in a check. This suite writes scratch deck dirs — one planted violation per
// refusal branch — runs the script over each, and holds it to exit 1 naming the violation,
// plus one valid dir exiting 0. #7730's two cases plant scratch spec dirs instead (through
// the script's spec/support dir overrides), quoting a missing deck through `seedGame` and
// through `cy.fixture`. No ruling: SPEC §2.6 L2/L3/L6, §9.4 deckbuilding and
// R180/R184/R290/R674/R1857001 already rule these refusals; the script and the predicate are
// referenced only.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { DECK_SIZE, DRAW_EVERY_TURN, HERO_HEALTH, LIBRARY_CAP, MAX_COPIES, RULE_MADE_DEF_IDS } from "@jackioh/engine/config";

import { isDeckableDef, type DeckableRow } from "../../../../e2e/support/deckable.ts";
import { allCardIds, CARD_NAMES, cardId, CARDS, tokenId, TOKEN_NAMES } from "../../../../e2e/support/cards.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const SCRIPT = join(ROOT, "e2e/scripts/check-fixtures.mjs");
/** A real spec file: every planted deck but the unknown-spec one names it, so only its own violation fires. */
const KNOWN_SPEC = "01-hotseat-full-game.cy.ts";
/** The rule-made Token: `token: true`, Token-tagged, and in RULE_MADE_DEF_IDS. */
const GLITCH = "classic-t-glitch";
/** The rule-made non-Token: R1857001's Dormant Starship, `token: false` with no Token tag. */
const STARSHIP = "stinkyscape-t-dormant-starship";

/** The catalog fields the deck gates and the #7109 name holds read (`crates/cards/catalog.json`). */
type CatalogRow = { token?: boolean; tags?: string[]; name?: string };

const catalog = JSON.parse(readFileSync(join(ROOT, "crates/cards/catalog.json"), "utf8")) as Record<string, CatalogRow>;

/**
 * Distinct deckable `core-*` ids, read off the catalog rather than restated (CLAUDE.md rule 9):
 * no Token flag, no Token tag, and made by no rule. Sorted so each plant is deterministic.
 */
const FILLERS: string[] = Object.keys(catalog)
  .filter((id) => id.startsWith("core-"))
  .filter((id) => {
    const def = catalog[id];
    return def !== undefined && def.token !== true && !(def.tags ?? []).includes("Token") && !RULE_MADE_DEF_IDS.includes(id);
  })
  .sort();

/** A handicap with every field valid but `deckSize: 0`: names R184 and suppresses the size check. */
const ZERO_DECK_HANDICAP = { deckSize: 0, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0 };

let scratch = "";

afterEach(() => {
  if (scratch !== "") rmSync(scratch, { recursive: true, force: true });
  scratch = "";
});

/**
 * A scratch deck dir holding one file: `payload` written as JSON, or written byte for
 * byte when it is a string (#7147's bad-JSON plant). `filename` may differ from the
 * payload's `id` (#7147's id-mismatch plant).
 */
function writeRawDeck(filename: string, payload: unknown): string {
  scratch = mkdtempSync(join(tmpdir(), "jackioh-check-fixtures-"));
  writeFileSync(join(scratch, `${filename}.json`), typeof payload === "string" ? payload : JSON.stringify(payload));
  return scratch;
}

function writeDeck(
  id: string,
  cards: string[],
  opts: {
    spec?: string;
    base?: true;
    handicap?: typeof ZERO_DECK_HANDICAP;
  } = {},
): string {
  return writeRawDeck(id, {
    id,
    spec: opts.spec ?? KNOWN_SPEC,
    description: `#6785 scratch deck ${id}: a planted pre-flight case, not a real fixture.`,
    cards,
    ...(opts.base === true ? { base: true } : {}),
    ...(opts.handicap === undefined ? {} : { handicap: opts.handicap }),
  });
}

/** An otherwise-valid deck payload, so only the plant's own mutation fires (#7147). */
function validPayload(id: string, cards: string[] = FILLERS.slice(0, DECK_SIZE)): Record<string, unknown> {
  return {
    id,
    spec: KNOWN_SPEC,
    description: `#7147 scratch deck ${id}: a planted pre-flight case, not a real fixture.`,
    cards,
    base: true,
  };
}

/** Every handicap field valid with `deckSize: DECK_SIZE`, so only the plant's mutation fires (#7147). */
const VALID_HANDICAP: Record<string, unknown> = {
  deckSize: DECK_SIZE,
  manaBonus: 0,
  manaCap: 4,
  extraOpeningCards: 0,
  extraDrawsPerTurn: 0,
};

function check(dir: string, env: Record<string, string> = {}): { status: number | null; output: string } {
  const run = spawnSync(process.execPath, [SCRIPT, dir], { encoding: "utf8", env: { ...process.env, ...env } });
  return { status: run.status, output: run.stdout + run.stderr };
}

/**
 * A scratch run tree for #7730's inverse pass: `decks/` holding one valid `base: true`
 * deck owned by the planted spec (so the file-side pass stays green), `specs/` holding
 * that spec, and `support/` holding a copy of the repo's `playthrough.ts` (so the #6969
 * derived-prefix holds stay green). The script reads all three through its
 * `JACKIOH_CHECK_FIXTURES_SPECS_DIR`/`JACKIOH_CHECK_FIXTURES_SUPPORT_DIR` overrides.
 */
function writeScratchTree(
  deckId: string,
  specName: string,
  specSource: string,
): { dir: string; env: Record<string, string> } {
  const root = mkdtempSync(join(tmpdir(), "jackioh-check-fixtures-"));
  scratch = root;
  const decks = join(root, "decks");
  const specs = join(root, "specs");
  const support = join(root, "support");
  mkdirSync(decks, { recursive: true });
  mkdirSync(specs, { recursive: true });
  mkdirSync(support, { recursive: true });
  writeFileSync(
    join(decks, `${deckId}.json`),
    JSON.stringify({
      id: deckId,
      spec: specName,
      description: `#7730 scratch deck ${deckId}: a planted pre-flight case, not a real fixture.`,
      cards: FILLERS.slice(0, DECK_SIZE),
      base: true,
    }),
  );
  writeFileSync(join(specs, specName), specSource);
  writeFileSync(join(support, "playthrough.ts"), readFileSync(join(ROOT, "e2e/support/playthrough.ts"), "utf8"));
  return {
    dir: decks,
    env: {
      JACKIOH_CHECK_FIXTURES_SPECS_DIR: specs,
      JACKIOH_CHECK_FIXTURES_SUPPORT_DIR: support,
    },
  };
}

/** `cards` of distinct fillers with the first doubled, still DECK_SIZE long: only the duplicate fires. */
function withDuplicate(ids: string[]): string[] {
  const [first, ...rest] = ids;
  if (first === undefined) throw new Error("no filler card to duplicate");
  return [first, first, ...rest];
}

/** The catalog row as the deck gates read it. */
function row(id: string): DeckableRow {
  const def = catalog[id];
  if (def === undefined) throw new Error(`catalog has no ${id}`);
  return { id, token: def.token, tags: def.tags ?? [] };
}

/** #7843: the turn-cap pair's documented swaps, as the script holds them (`PAIR_SWAPS`). */
const SWAPS: [string, string][] = [
  ["core-026", "core-016"],
  ["core-100", "core-075"],
];

/** A base deck holding both swapped-out cards plus distinct fillers, and the reserves deck the swaps derive from it. */
function pairCards(): { base: string[]; derived: string[] } {
  const swapIds = new Set(SWAPS.flat());
  const base = [...SWAPS.map(([out]) => out), ...FILLERS.filter((id) => !swapIds.has(id)).slice(0, DECK_SIZE - SWAPS.length)];
  const derived = base.map((card) => SWAPS.find(([out]) => out === card)?.[1] ?? card);
  return { base, derived };
}

/**
 * #7843: a scratch tree holding `08-do-nothing-<seat>` and `08-reserves-<seat>` with the given cards, both
 * `base: true` so the quoting rule leaves them alone and only the pairing rule speaks. `only` leaves the
 * other file out.
 */
function writePair(
  baseCards: string[],
  derivedCards: string[],
  only?: "base" | "derived",
): { dir: string; env: Record<string, string> } {
  const tree = writeScratchTree("08-do-nothing-a", "zz-7843.cy.ts", `describe("zz-7843 scratch spec", () => {});\n`);
  const put = (id: string, cards: string[]) =>
    writeFileSync(join(tree.dir, `${id}.json`), JSON.stringify({ ...validPayload(id, cards), spec: "zz-7843.cy.ts" }));
  put("08-do-nothing-a", baseCards);
  put("08-reserves-a", derivedCards);
  if (only === "base") rmSync(join(tree.dir, "08-reserves-a.json"));
  if (only === "derived") rmSync(join(tree.dir, "08-do-nothing-a.json"));
  return tree;
}

describe("check-fixtures", () => {
  it("#6785 a valid scratch dir exits 0", () => {
    expect(FILLERS.length).toBeGreaterThanOrEqual(DECK_SIZE);
    // Since #7730 the repo's specs quote real decks, so a scratch decks dir alone no longer
    // agrees with them: the valid tree plants its own spec (plus support) dir too, all quoting
    // nothing missing, and the whole tree exits 0.
    const tree = writeScratchTree(
      "zz-6785-valid",
      "zz-6785-valid.cy.ts",
      `describe("zz-6785 scratch spec", () => {
  it("deals the valid deck", () => {
    cy.seedGame({ seed: "zz-6785-seed", a: "zz-6785-valid", b: "zz-6785-valid" });
  });
});
`,
    );
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(0);
    expect(output).toContain("deck fixture(s) OK");
  });

  it("#6785 a Token by flag fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-token", [...FILLERS.slice(0, DECK_SIZE - 1), GLITCH], { base: true }));
    expect(status, output).toBe(1);
    expect(output).toContain(GLITCH);
    expect(output).toContain("L3");
  });

  it("#6785 a Token by tag is refused by the predicate", () => {
    // No catalog row reaches the script's tag disjunct without tripping its flag disjunct first:
    // all 244 `Token`-tagged rows also carry `token: true` (and vice versa), so the tag-only case
    // is pinned on the predicate with a synthetic row instead of through the script.
    expect(isDeckableDef({ id: "zz-6785-tag-only", token: false, tags: ["Token"] })).toBe(false);
  });

  it("#6785 a rule-made id fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-rule-made", [...FILLERS.slice(0, DECK_SIZE - 1), STARSHIP], { base: true }));
    expect(status, output).toBe(1);
    expect(output).toContain(STARSHIP);
    expect(output).toContain("R674");
    expect(output).toContain("R1857001");
  });

  it("#6785 a duplicate copy fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-duplicate", withDuplicate(FILLERS.slice(0, DECK_SIZE - 1)), { base: true }));
    expect(status, output).toBe(1);
    expect(output).toContain("appears twice");
    expect(output).toContain("L3");
  });

  it("#6785 a wrong size fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-size", FILLERS.slice(0, DECK_SIZE - 1), { base: true }));
    expect(status, output).toBe(1);
    expect(output).toContain("DECK_SIZE");
    expect(output).toContain(String(DECK_SIZE));
    expect(output).toContain("L2");
  });

  it("#6785 a bad handicap fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-handicap", FILLERS.slice(0, DECK_SIZE), { base: true, handicap: ZERO_DECK_HANDICAP }));
    expect(status, output).toBe(1);
    expect(output).toContain("R184");
    expect(output).toContain(String(LIBRARY_CAP));
  });

  it("#6785 an unknown spec fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-unknown-spec", FILLERS.slice(0, DECK_SIZE), { base: true, spec: "zz-6785-no-such-spec" }));
    expect(status, output).toBe(1);
    expect(output).toContain("unknown spec");
  });

  it("#6785 an unquoted deck fails naming it", () => {
    const { status, output } = check(writeDeck("zz-6785-unquoted", FILLERS.slice(0, DECK_SIZE)));
    expect(status, output).toBe(1);
    expect(output).toContain("no spec or support file quotes");
  });

  it("#7147 bad JSON fails naming it", () => {
    const { status, output } = check(writeRawDeck("zz-7147-bad-json", "{ not valid json"));
    expect(status, output).toBe(1);
    expect(output).toContain("not valid JSON");
  });

  it("#7147 id mismatch fails naming it", () => {
    const { status, output } = check(writeRawDeck("zz-7147-id-mismatch", validPayload("zz-7147-id-other")));
    expect(status, output).toBe(1);
    expect(output).toContain('"id" is "zz-7147-id-other"');
    expect(output).toContain('expected "zz-7147-id-mismatch"');
  });

  it("#7147 missing spec fails naming it", () => {
    const id = "zz-7147-missing-spec";
    const { status, output } = check(
      writeRawDeck(id, {
        id,
        description: `#7147 scratch deck ${id}: a planted pre-flight case, not a real fixture.`,
        cards: FILLERS.slice(0, DECK_SIZE),
        base: true,
      }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain('missing "spec"');
  });

  it("#7147 missing description fails naming it", () => {
    const id = "zz-7147-missing-description";
    const { status, output } = check(
      writeRawDeck(id, {
        id,
        spec: KNOWN_SPEC,
        cards: FILLERS.slice(0, DECK_SIZE),
        base: true,
      }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain('missing "description"');
  });

  it("#7147 non-true base fails naming it", () => {
    const id = "zz-7147-non-true-base";
    const { status, output } = check(writeRawDeck(id, { ...validPayload(id), base: false }));
    expect(status, output).toBe(1);
    expect(output).toContain('"base" must be true when present');
  });

  it("#7147 non-array cards fails naming it", () => {
    const id = "zz-7147-non-array-cards";
    const { status, output } = check(writeRawDeck(id, { ...validPayload(id), cards: "core-001" }));
    expect(status, output).toBe(1);
    expect(output).toContain('"cards" must be an array');
  });

  it("#7147 unknown catalog id fails naming it", () => {
    const missing = "zz-7147-no-such-card";
    const id = "zz-7147-unknown-id";
    const { status, output } = check(
      writeRawDeck(id, validPayload(id, [...FILLERS.slice(0, DECK_SIZE - 1), missing])),
    );
    expect(status, output).toBe(1);
    expect(output).toContain(`"${missing}" is not in the catalog`);
    expect(output).toContain("L6");
  });

  it("#7147 non-object handicap fails naming it", () => {
    const id = "zz-7147-non-object-handicap";
    const { status, output } = check(writeRawDeck(id, { ...validPayload(id), handicap: "fast" }));
    expect(status, output).toBe(1);
    expect(output).toContain('"handicap" must be an object');
    expect(output).toContain("R180");
  });

  it("#7147 bad handicap field fails naming it", () => {
    const id = "zz-7147-bad-handicap-field";
    const { status, output } = check(
      writeRawDeck(id, { ...validPayload(id), handicap: { ...VALID_HANDICAP, manaBonus: -1 } }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain("handicap.manaBonus must be a non-negative integer");
    expect(output).toContain("R180");
  });

  it("#7147 missing handicap field fails naming it", () => {
    const id = "zz-7147-missing-handicap-field";
    const { status, output } = check(
      writeRawDeck(id, {
        ...validPayload(id),
        handicap: { deckSize: DECK_SIZE, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0 },
      }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain("handicap.manaBonus must be a non-negative integer");
    expect(output).toContain("R180");
  });

  it("#7147 out-of-range deckSize fails naming it", () => {
    const id = "zz-7147-out-of-range-decksize";
    const { status, output } = check(
      writeRawDeck(id, { ...validPayload(id), handicap: { ...VALID_HANDICAP, deckSize: LIBRARY_CAP + 1 } }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain(`handicap.deckSize must be between 1 and ${LIBRARY_CAP}`);
    expect(output).toContain("R184");
  });

  it("#7147 bad heroHealth fails naming it", () => {
    const id = "zz-7147-bad-hero-health";
    const { status, output } = check(
      writeRawDeck(id, { ...validPayload(id), handicap: { ...VALID_HANDICAP, heroHealth: 0 } }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain("handicap.heroHealth must be a positive integer");
    expect(output).toContain("R290");
  });

  it("#7147 unknown handicap field fails naming it", () => {
    const id = "zz-7147-unknown-handicap-field";
    const { status, output } = check(
      writeRawDeck(id, { ...validPayload(id), handicap: { ...VALID_HANDICAP, foo: 1 } }),
    );
    expect(status, output).toBe(1);
    expect(output).toContain("handicap.foo is not a handicap field");
    expect(output).toContain("R180");
  });

  /**
   * #8183: a scratch run for raw payloads: `decks/` holds one file per entry (each `base: true`,
   * so no spec must quote them) and `specs/` holds one spec quoting nothing, so the #7730 inverse
   * pass stays silent and only the planted violations fire. The repo's support dir still applies,
   * so the #6969 derived-prefix holds keep running as they do for every other scratch case.
   */
  function checkScratchDecks(decksById: Record<string, Record<string, unknown>>): {
    status: number | null;
    output: string;
  } {
    const root = mkdtempSync(join(tmpdir(), "jackioh-check-fixtures-"));
    scratch = root;
    const decks = join(root, "decks");
    const specs = join(root, "specs");
    mkdirSync(decks, { recursive: true });
    mkdirSync(specs, { recursive: true });
    for (const [id, body] of Object.entries(decksById)) {
      writeFileSync(
        join(decks, `${id}.json`),
        JSON.stringify({ ...validPayload(id), spec: "zz-8183", ...body }),
      );
    }
    writeFileSync(join(specs, "zz-8183.cy.ts"), `describe("zz-8183 scratch spec", () => {});\n`);
    return check(decks, { JACKIOH_CHECK_FIXTURES_SPECS_DIR: specs });
  }

  it("#8183 every engine handicap field inside its range passes", () => {
    const { status, output } = checkScratchDecks({
      "zz-8183-full": {
        handicap: {
          ...VALID_HANDICAP,
          heroHealth: 20,
          heroFloor: 5,
          poolHold: true,
          tutorialCardsOnly: true,
          deckCopies: 2,
          heroArmor: 3,
          fewerOpeningCards: 2,
          drawEvery: DRAW_EVERY_TURN,
        },
      },
      "zz-8183-zeros": { handicap: { ...VALID_HANDICAP, heroArmor: 0, fewerOpeningCards: 0 } },
    });
    expect(status, output).toBe(0);
  });

  it("#8183 each out-of-range new field fails naming the engine's rule", () => {
    const cases: { name: string; handicap: Record<string, unknown>; message: string }[] = [
      {
        name: "deck-copies-zero",
        handicap: { ...VALID_HANDICAP, deckCopies: 0 },
        message: "handicap.deckCopies must be a positive integer (R2433001)",
      },
      {
        name: "hero-armor-negative",
        handicap: { ...VALID_HANDICAP, heroArmor: -1 },
        message: "handicap.heroArmor must be a non-negative integer (R2922000)",
      },
      {
        name: "fewer-opening-negative",
        handicap: { ...VALID_HANDICAP, fewerOpeningCards: -1 },
        message: "handicap.fewerOpeningCards must be a non-negative integer (R3582000)",
      },
      {
        name: "draw-every-below-least",
        handicap: { ...VALID_HANDICAP, drawEvery: DRAW_EVERY_TURN - 1 },
        message: "handicap.drawEvery must be a positive integer (R3582000)",
      },
      {
        name: "hero-floor-zero",
        handicap: { ...VALID_HANDICAP, heroFloor: 0 },
        message: `handicap.heroFloor must be between 1 and the hero's starting health ${HERO_HEALTH} (R2201000)`,
      },
      {
        name: "hero-floor-above-default",
        handicap: { ...VALID_HANDICAP, heroFloor: HERO_HEALTH + 1 },
        message: `handicap.heroFloor must be between 1 and the hero's starting health ${HERO_HEALTH} (R2201000)`,
      },
      {
        name: "hero-floor-above-hero-health",
        handicap: { ...VALID_HANDICAP, heroHealth: 10, heroFloor: 11 },
        message: "handicap.heroFloor must be between 1 and the hero's starting health 10 (R2201000)",
      },
      {
        name: "non-integer-mana",
        handicap: { ...VALID_HANDICAP, manaBonus: 1.5 },
        message: "handicap.manaBonus must be a non-negative integer (R180)",
      },
      {
        name: "string-deck-size",
        handicap: { ...VALID_HANDICAP, deckSize: "25" },
        message: "handicap.deckSize must be a non-negative integer (R180)",
      },
      {
        name: "non-boolean-pool-hold",
        handicap: { ...VALID_HANDICAP, poolHold: 1 },
        message: "handicap.poolHold must be a boolean (R2201001)",
      },
      {
        name: "non-boolean-tutorial-only",
        handicap: { ...VALID_HANDICAP, tutorialCardsOnly: "yes" },
        message: "handicap.tutorialCardsOnly must be a boolean (R2533000)",
      },
    ];
    const { status, output } = checkScratchDecks(
      Object.fromEntries(cases.map(({ name, handicap }) => [`zz-8183-${name}`, { handicap }])),
    );
    expect(status, output).toBe(1);
    for (const { name, message } of cases) {
      expect(output, name).toContain(`decks/zz-8183-${name}.json: ${message}`);
    }
  });

  it("#8183 a misspelled handicap key still fails", () => {
    const { status, output } = checkScratchDecks({
      "zz-8183-misspelled-key": { handicap: { ...VALID_HANDICAP, heroArmour: 1 } },
    });
    expect(status, output).toBe(1);
    expect(output).toContain("handicap.heroArmour is not a handicap field");
    expect(output).toContain("R180");
  });

  it("#8183 deckCopies lets a deck repeat a card", () => {
    const copies = MAX_COPIES + 1;
    const pool = FILLERS.slice(0, DECK_SIZE - copies + 1);
    const [first, ...rest] = pool;
    if (first === undefined) throw new Error("no filler card to repeat");
    // A DECK_SIZE deck holding `first` exactly `copies` times: the handicap allows it.
    const allowedCards = [...Array<string>(copies).fill(first), ...rest];
    // One more copy past the handicap's limit refuses naming the handicap's rule.
    const overCards = [...Array<string>(copies + 1).fill(first), ...rest.slice(1)];
    const allowedRun = checkScratchDecks({
      "zz-8183-copies-allowed": {
        handicap: { ...VALID_HANDICAP, deckCopies: copies },
        cards: allowedCards,
      },
    });
    expect(allowedRun.status, allowedRun.output).toBe(0);
    const deniedRun = checkScratchDecks({ "zz-8183-copies-denied": { cards: allowedCards } });
    expect(deniedRun.status, deniedRun.output).toBe(1);
    expect(deniedRun.output).toContain("appears twice");
    const overRun = checkScratchDecks({
      "zz-8183-copies-over": {
        handicap: { ...VALID_HANDICAP, deckCopies: copies },
        cards: overCards,
      },
    });
    expect(overRun.status, overRun.output).toBe(1);
    expect(overRun.output).toContain(`appears more than ${copies} times`);
    expect(overRun.output).toContain("R2433001");
  });

  it("#7730 a seedGame deck id with no file fails naming the spec and the key", () => {
    const specName = "zz-7730-seedgame.cy.ts";
    const tree = writeScratchTree(
      "99-7730-valid",
      specName,
      `describe("zz-7730 scratch spec", () => {
  it("deals a missing deck", () => {
    cy.seedGame({ seed: "99-7730-seed-19", a: "99-7730-missing", b: "99-7730-valid" });
  });
});
`,
    );
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(1);
    expect(output).toContain("1 problem(s)");
    expect(output).toContain(specName);
    expect(output).toContain("99-7730-missing");
    // The key-shaped `seed:` value is excluded by name: only the dealt id fails.
    expect(output).not.toContain("99-7730-seed-19");
  });

  it("#7730 a cy.fixture decks path with no file fails naming the spec and the key", () => {
    const specName = "zz-7730-fixture.cy.ts";
    const tree = writeScratchTree(
      "99-7730-valid",
      specName,
      `describe("zz-7730 scratch spec", () => {
  it("loads a missing deck", () => {
    cy.seedGame({ seed: "99-7730-seed-7", a: "99-7730-valid", b: "99-7730-valid" });
    cy.fixture("decks/nope.json");
  });
});
`,
    );
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(1);
    expect(output).toContain("1 problem(s)");
    expect(output).toContain(specName);
    expect(output).toContain("nope");
    expect(output).not.toContain("99-7730-seed-7");
  });

  it("#7843 the repo's four 08 decks pass the pairing rule", () => {
    const { status, output } = check(join(ROOT, "e2e/fixtures/decks"));
    expect(status, output).toBe(0);
  });

  it("#7843 a reserves deck that is its base with the two swaps passes, in any order", () => {
    const { base, derived } = pairCards();
    const tree = writePair(base, [...derived].reverse());
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(0);
  });

  it("#7843 a base changed without its reserves fails naming both decks and the card", () => {
    const { base, derived } = pairCards();
    const extra = FILLERS.find((id) => !base.includes(id) && !derived.includes(id));
    if (extra === undefined) throw new Error("no spare filler");
    const edited = [...base.slice(0, -1), extra];
    const tree = writePair(edited, derived);
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(1);
    expect(output).toContain("decks/08-reserves-a.json differs from decks/08-do-nothing-a.json");
    expect(output).toContain(extra);
    expect(output).toContain(base[base.length - 1]);
  });

  it("#7843 a reserves deck changed without its base fails naming both decks and the card", () => {
    const { base, derived } = pairCards();
    const extra = FILLERS.find((id) => !base.includes(id) && !derived.includes(id));
    if (extra === undefined) throw new Error("no spare filler");
    const edited = [...derived.slice(0, -1), extra];
    const tree = writePair(base, edited);
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(1);
    expect(output).toContain("decks/08-reserves-a.json differs from decks/08-do-nothing-a.json");
    expect(output).toContain(extra);
    expect(output).toContain(derived[derived.length - 1]);
  });

  it("#7843 a reserves deck that kept a swapped-out card fails naming it", () => {
    const { base } = pairCards();
    const tree = writePair(base, base);
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(1);
    expect(output).toContain("core-016");
    expect(output).toContain("core-026");
  });

  it("#7843 a base lacking a swapped-out card fails naming it", () => {
    const { base, derived } = pairCards();
    const spare = FILLERS.find((id) => !base.includes(id) && !derived.includes(id));
    if (spare === undefined) throw new Error("no spare filler");
    const tree = writePair(
      base.map((card) => (card === "core-026" ? spare : card)),
      derived,
    );
    const { status, output } = check(tree.dir, tree.env);
    expect(status, output).toBe(1);
    expect(output).toContain("decks/08-do-nothing-a.json lacks core-026");
  });

  it("#7843 a pair with one file missing fails naming the missing deck", () => {
    const { base, derived } = pairCards();
    for (const [only, absent] of [
      ["base", "08-reserves-a"],
      ["derived", "08-do-nothing-a"],
    ] as const) {
      const tree = writePair(base, derived, only);
      const { status, output } = check(tree.dir, tree.env);
      expect(status, output).toBe(1);
      expect(output).toContain(`decks/${absent}.json is missing`);
    }
  });

  it("#6785 the predicate and the script agree on every planted card row", () => {
    expect(RULE_MADE_DEF_IDS).toContain(GLITCH);
    expect(RULE_MADE_DEF_IDS).toContain(STARSHIP);
    expect(row(GLITCH).token).toBe(true);
    expect(row(STARSHIP).token).toBe(false);
    expect(row(STARSHIP).tags).not.toContain("Token");
    expect(isDeckableDef(row(GLITCH))).toBe(false);
    expect(isDeckableDef(row(STARSHIP))).toBe(false);
    for (const id of FILLERS.slice(0, DECK_SIZE)) expect(isDeckableDef(row(id))).toBe(true);
  });

  // #7109 holds `e2e/support/cards.ts`'s hand-kept name tables to the catalog, so a
  // rename or reprint fails here naming the drifted card instead of far away in a spec
  // that looks the card up by name. Held, not generated (#6977's rejected alternative):
  // Core names change rarely, and the message tells the editor exactly what to update.
  it("#7109 Core names match the catalog", () => {
    const coreIds = Object.keys(catalog).filter((id) => /^core-\d{3}$/.test(id));
    expect(Object.keys(CARD_NAMES).length, "CARD_NAMES count drifted from the catalog").toBe(coreIds.length);
    expect(allCardIds().length, "allCardIds() count drifted from the catalog").toBe(coreIds.length);
    for (const [key, name] of Object.entries(CARD_NAMES)) {
      const id = cardId(Number(key));
      expect(catalog[id]?.name, `${id}: CARD_NAMES[${key}] drifted from the catalog`).toBe(name);
    }
    for (const id of coreIds) {
      expect(CARD_NAMES[Number(id.slice("core-".length))], `${id}: catalog has no CARD_NAMES entry`).toBe(catalog[id]?.name);
    }
  });

  it("#7109 token names resolve in the catalog", () => {
    for (const [key, name] of Object.entries(TOKEN_NAMES)) {
      const id = tokenId(key);
      expect(catalog[id]?.name, `${id}: TOKEN_NAMES[${key}] drifted from the catalog`).toBe(name);
    }
  });

  it("#7109 CARDS are deckable catalog ids", () => {
    for (const id of Object.values(CARDS)) {
      expect(catalog[id] !== undefined, `${id}: CARDS value missing from the catalog`).toBe(true);
      expect(isDeckableDef(row(id)), `${id}: CARDS value is not deckable`).toBe(true);
    }
  });

  it("#6900 the fixture gate matches isDeckableDef on every catalog entry", async () => {
    const fixture = (await import(pathToFileURL(join(ROOT, "e2e/scripts/fixture-deckable.mjs")).href)) as {
      isFixtureDeckableDef: (gateRow: DeckableRow, ruleMadeIds: readonly string[]) => boolean;
    };
    // Synthetic rows splitting the gate's disjuncts apart: no catalog row does — every
    // `Token`-tagged entry also carries `token: true` — so the flag-only and tag-only rows are what
    // fail the pull request if either copy gains or drops one exclusion without the other. The
    // ordinary and untagged rows pin the deckable outcome from the other side.
    const synthetic: DeckableRow[] = [
      { id: "zz-6900-flag-only", token: true, tags: [] },
      { id: "zz-6900-tag-only", token: false, tags: ["Token"] },
      { id: "zz-6900-deckable", token: false, tags: [] },
      { id: "zz-6900-untagged", tags: [] },
    ];
    const rows: DeckableRow[] = [
      ...Object.keys(catalog).map((id): DeckableRow => row(id)),
      ...synthetic,
    ];
    let refusals = 0;
    for (const gateRow of rows) {
      if (!isDeckableDef(gateRow)) refusals += 1;
      // No third copy of the gate here: the test only demands the two predicates agree.
      expect(
        fixture.isFixtureDeckableDef(gateRow, RULE_MADE_DEF_IDS),
        `${gateRow.id}: fixture-deckable.mjs disagrees with isDeckableDef (one copy changed the deck gate without the other)`,
      ).toBe(isDeckableDef(gateRow));
    }
    // The sweep is not vacuous: the catalog holds refused rows (Tokens and the two rule-made ids).
    expect(refusals).toBeGreaterThan(0);
  });
});
