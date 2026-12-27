// The Almanac and the deck builder, set by set (#8903): `ROWS` has one row for each set in `SHIPPED_SETS`, so
// a new set is covered by adding its row, and a set with none fails by name. The grid draws every card, so the
// last describe draws it once and its tests share it, each narrowing it by a chip. The deck builder's tests
// draw only the filter bar, and run before the grid is up, as both bars carry the same test ids.
// A set held back from the shelf is filters.test.ts's.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import type { CardDef, SetName, Tag } from "@jackioh/shared";
import { SHIPPED_SETS } from "@jackioh/shared";
import { CATALOG } from "@jackioh/cards";
import { GLITCH_DEF_ID } from "@jackioh/engine/config";

import { closeInspect } from "../cards/index.ts";
import type { SetMarkKind } from "../cards/setMark.ts";
import { currentCatalog } from "../game/currentCatalog.ts";
import FilterBar from "../game/deckbuilder/FilterBar.tsx";
import {
  ALMANAC_CHIP_TAGS,
  ALMANAC_SHIPPED_CHIP_TAGS,
  DEFAULT_FILTER,
  DEFAULT_SORT,
  FILTER_TAGS,
  shippedTags,
  visiblePool,
} from "../game/deckbuilder/filters.ts";
import { CARD_POOL, DB_FILTERS, filterSetId, filterTagId } from "../game/deckbuilder/testids.ts";
import { chips, shownIds } from "../test/ui.ts";
import AlmanacRoute from "./almanac.tsx";

type Row = {
  /** A card of the set a deck may hold, and the mark its face wears (R503). */
  sample: string;
  mark: SetMarkKind;
  /** A token of the set, which no deck holds (L3); Classic's only one is Glitch, shown nowhere (R674). */
  token?: string;
  /** The art family the sample card is drawn in, for a set whose own art is checked here. */
  art?: string;
};

const ROWS: Partial<Record<SetName, Row>> = {
  Core: { sample: "core-001", mark: "core", token: "core-t-rush" },
  Classic: { sample: "classic-001", mark: "classic" },
  "Classic+": { sample: "classicplus-001", mark: "classic-plus", token: "classicplus-012-1" },
  Meditative: { sample: "meditative-027", mark: "meditative", token: "meditative-028-1" },
  "Meditative+": { sample: "meditativeplus-001", mark: "meditative-plus", token: "meditativeplus-001-1" },
  Stinkyscape: { sample: "stinkyscape-017", mark: "stinkyscape", token: "stinkyscape-137-1" },
  "Training Grounds": { sample: "traininggrounds-036", mark: "training-grounds", token: "traininggrounds-039-1", art: "dummy" },
  "Stinkyscape+": { sample: "stinkyscapeplus-001", mark: "stinkyscape-plus", token: "stinkyscapeplus-133-1", art: "stinkyscapeplus" },
  "Felinors vs Humans": { sample: "felinorsvshumans-001", mark: "felinors-vs-humans", token: "felinorsvshumans-016-1" },
  "Stinkyscape++": { sample: "stinkyscapeplusplus-001", mark: "stinkyscape-plus-plus", token: "stinkyscapeplusplus-006-1" },
  Vainglorious: { sample: "vainglorious-001", mark: "vainglorious", token: "vainglorious-004-1" },
  "Vainglorious+": { sample: "vaingloriousplus-001", mark: "vainglorious-plus", token: "vaingloriousplus-004-1" },
};

// Only the cards whose art is checked are painted: painting every face is slow (#6162).
vi.mock("../cards/art/CardArt.tsx", async (importOriginal) => {
  const real = await importOriginal<typeof import("../cards/art/CardArt.tsx")>();
  return {
    ...real,
    CardArt: (props: Parameters<typeof real.CardArt>[0]) =>
      Object.values(ROWS).some((row) => row.art !== undefined && row.sample === props.defId) ? <real.CardArt {...props} /> : null,
  };
});

function rowOf(set: SetName): Row {
  const row = ROWS[set];
  if (row === undefined) throw new Error(`${set} ships with no row in ROWS (#8903): add its sample card and mark`);
  return row;
}

/** Every card the Almanac opens with (R8851002: Infinite Assault off): the sets that ship, Glitch excepted (R674). */
const SHELF: readonly CardDef[] = Object.values(currentCatalog().cards).filter(
  (def) => def.id !== GLITCH_DEF_ID && SHIPPED_SETS.includes(def.set),
);

const idsOf = (keep: (def: CardDef) => boolean): string[] => SHELF.filter(keep).map((def) => def.id).sort();

const pool = (): readonly string[] =>
  visiblePool(currentCatalog(), null, { ...DEFAULT_FILTER, ownedOnly: false }, DEFAULT_SORT);

/** R8851000: the tags issue #8851 took off every card, of those the Stinkyscape sets carried. */
const REMOVED_TAGS: readonly Tag[] = ["War Doctrine", "Automa-α", "Automa-β", "Automa-γ", "Automa-δ", "Automa-Ω", "Automa-ζ", "Paperclip"];

const deckBar = (count: number) => (
  <FilterBar filter={DEFAULT_FILTER} onFilter={() => {}} sort={DEFAULT_SORT} onSort={() => {}} count={count} />
);

describe("R1380 R1381 R1883000 R2202001 R3572000 the deck builder offers every shipped set", () => {
  afterEach(cleanup);

  it("R1380 the pool holds each set's sample card and not its token, and the bar's set chips are the shipped sets", () => {
    const offered = new Set(pool());
    for (const set of SHIPPED_SETS) {
      const { sample, token } = rowOf(set);
      expect(CATALOG[sample]?.set, sample).toBe(set);
      expect(offered.has(sample), sample).toBe(true);
      if (token === undefined) continue;
      expect(CATALOG[token], token).toMatchObject({ set, token: true });
      expect(offered.has(token), token).toBe(false);
    }

    render(deckBar(offered.size));
    expect(chips("Set")).toEqual([...SHIPPED_SETS]);
  });

  it("R1381 R1883000 R3572000 R8851000 a tag a deckable card carries has a deck chip, a token's alone and a removed one none", () => {
    const fixture: CardDef = { ...(CATALOG["meditative-027"] as CardDef), id: "meditative-fixture", tags: ["Wincon"] };
    expect([...shippedTags(FILTER_TAGS, [fixture])]).toEqual(["Wincon"]);

    const offered = pool();
    const deckable = new Set<Tag>(offered.flatMap((id) => currentCatalog().cards[id]?.tags ?? []));
    const shipped = SHELF.flatMap((def) => def.tags);
    const elsewhere = new Set(shipped.filter((tag) => !deckable.has(tag)));
    expect(deckable.size).toBeGreaterThan(0);
    expect(elsewhere.size).toBeGreaterThan(0);

    render(deckBar(offered.length));
    // Read once: a role query walks the whole bar (#5092).
    const deckChips = chips("Tag");
    for (const tag of deckable) expect(deckChips, tag).toContain(tag);
    for (const tag of elsewhere) expect(deckChips, tag).not.toContain(tag);
    // The Stinkyscape sets' own tags, by name: the catalog alone would not miss one that left every card.
    for (const tag of ["Drone Core", "Weapon", "Mindustrial", "Mineral"] satisfies Tag[]) expect(deckChips, tag).toContain(tag);
    for (const tag of REMOVED_TAGS) expect(ALMANAC_CHIP_TAGS, tag).not.toContain(tag);
  });
});

/** The whole grid outruns vitest's 5 s default on a loaded runner: almanac.test.tsx's limit for it. */
const SLOW_GRID = { timeout: 30_000 } as const;

describe("R503 R1380 R1883000 R2202001 R3572000 every shipped set on one Almanac", SLOW_GRID, () => {
  let drawn = false;
  /** Draws the Almanac, the first time a test asks for it. */
  const almanac = (): void => {
    if (drawn) return;
    render(<AlmanacRoute />);
    drawn = true;
  };

  beforeAll(() => {
    window.localStorage.clear();
    window.history.replaceState(null, "", "/");
    // An account read that never answers: a screen that asked the server would sit on it.
    vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
  });

  afterAll(() => {
    closeInspect();
    cleanup();
    vi.unstubAllGlobals();
  });

  const pressedChips = (): HTMLElement[] => [
    ...screen.getByTestId(DB_FILTERS).querySelectorAll<HTMLElement>(".db-chip[aria-pressed]:not([aria-pressed='false'])"),
  ];

  /**
   * Leaves one chip keeping and every other off (R5528000: keep, hide, off). It is picked before the others are
   * dropped, so the grid stays narrow: drawing every card again is what takes the time.
   */
  const keepOnly = (testId: string): void => {
    const chip = screen.getByTestId(testId);
    const others = pressedChips().filter((other) => other !== chip);
    if (chip.getAttribute("aria-pressed") === "false") fireEvent.click(chip);
    for (const other of others) {
      if (other.getAttribute("aria-pressed") === "true") fireEvent.click(other);
      fireEvent.click(other);
    }
    expect(pressedChips().map((each) => `${each.dataset.testid ?? ""} ${each.getAttribute("aria-pressed") ?? ""}`)).toEqual([
      `${testId} true`,
    ]);
  };

  it("R503 every set's cards are on the shelf, and its sample card wears its mark and its art", () => {
    almanac();
    // One walk of the grid: a query per card walks every cell again (#5223).
    const cells = new Map(
      Array.from(screen.getByTestId(CARD_POOL).querySelectorAll<HTMLElement>(".db-card"), (cell) => [cell.dataset.card, cell]),
    );
    for (const set of SHIPPED_SETS) {
      const { sample, mark, art } = rowOf(set);
      const ids = idsOf((def) => def.set === set);
      expect(ids.length, set).toBeGreaterThan(0);
      for (const id of ids) expect(cells.has(id), id).toBe(true);

      const cell = cells.get(sample);
      const face = cell?.querySelector(".cf-set");
      expect(face, sample).toHaveAttribute("data-set", set);
      expect(face, sample).toHaveAttribute("data-set-mark", mark);
      expect(face, sample).toHaveAttribute("aria-label", `${set} set`);
      if (art === undefined) continue;
      const picture = cell?.querySelector<HTMLElement>(".cf-art");
      expect(picture?.dataset.art, sample).toBe("procedural");
      expect(picture?.dataset.artFamily, sample).toBe(art);
    }
  });

  for (const set of SHIPPED_SETS) {
    it(`R1380 the ${set} chip keeps exactly its cards`, () => {
      almanac();
      keepOnly(filterSetId(set));
      expect([...shownIds()].sort()).toEqual(idsOf((def) => def.set === set));
    });
  }

  it("R1381 every tag of every shipped set has an Almanac chip", () => {
    almanac();
    const tagChips = chips("Tag");
    expect(tagChips).toEqual([...ALMANAC_SHIPPED_CHIP_TAGS]);
    const shipped = new Set(SHELF.flatMap((def) => def.tags));
    for (const tag of shipped) expect(tagChips, tag).toContain(tag);
  });

  it("R1883000 the Drone Core chip keeps exactly the Drone Cores", () => {
    almanac();
    keepOnly(filterTagId("Drone Core"));
    const drones = idsOf((def) => def.tags.includes("Drone Core"));
    expect(drones.length).toBeGreaterThan(0);
    expect([...shownIds()].sort()).toEqual(drones);
  });

  it("R3572000 the Mineral chip keeps exactly the Minerals", () => {
    almanac();
    keepOnly(filterTagId("Mineral"));
    const minerals = idsOf((def) => def.tags.includes("Mineral"));
    expect(minerals.length).toBeGreaterThan(0);
    expect([...shownIds()].sort()).toEqual(minerals);
  });
});
