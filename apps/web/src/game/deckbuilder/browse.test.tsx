// Polish 6, slice D: browsing and building in the deck editor (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, B30–B41;
// the pure half is filters.test.ts, the pixel half e2e/cypress/component/deckbuilder-layout.cy.tsx).
// Since R250 the editor is one saved deck of the deck workshop, so every test mounts `DeckWorkshop`.
// Every validator sentence is computed with the validator, never typed: messages.test.ts fails any
// client source, tests included, that spells one out.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { CardCost, CardDef, CardFace, CardType, Rarity, Tag } from "@jackioh/shared";
import { validateDeck, type CatalogSnapshot, type Collection } from "@jackioh/validator";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG as CORE_CATALOG } from "@jackioh/cards";
import { DECK_AUTOSAVE_DEBOUNCE_MS } from "@jackioh/server-config";
import { CHINESE } from "../../cards/chinese.ts";
import {
  CARD_SETTINGS_DEFAULTS,
  INSPECT_CLOSE,
  INSPECT_DETAIL,
  INSPECT_FACE_BASE,
  INSPECT_HOVER,
  INSPECT_SHEET,
  closeInspect,
  writeCardSettings,
} from "../../cards/index.ts";
// The barrel re-exports the inspect testids but not the timing constants; this is the file the
// Surface names for them.
import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../../cards/inspect/constants.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import type { StatsLoading } from "../../net/api.ts";
import { KBD_TESTID } from "../../shortcuts/Kbd.tsx";
import { DECK_STATUS_MS } from "./DeckEditor.tsx";
import DeckWorkshop from "./DeckWorkshop.tsx";
import { DECK_SIZE } from "./deckSize.ts";
import FilterBar from "./FilterBar.tsx";
import {
  COST_BUCKETS,
  DECK_CHIP_TAGS,
  DEFAULT_FILTER,
  DEFAULT_SORT,
  FILTER_KEYWORDS,
  FILTER_RARITIES,
  FILTER_SETS,
  FILTER_TYPES,
  deckListOrder,
  visiblePool,
  type SortKey,
} from "./filters.ts";
import { poolWindow, type PoolBand, type PoolShape } from "./poolWindow.ts";
import { fixtureCatalog, fixtureCollection, legalDecks } from "./fixtures.ts";
import type { DeckSyncApi } from "./sync.ts";
import { decksResponse, fakeDeckServer, manualClock, quietDeckApi, savedDeck } from "./testkit.ts";
import {
  CARD_POOL,
  poolCardId,
  poolRateId,
  DB_DETAIL_ADD,
  DB_EMPTY,
  DB_FILTER_CLEAR,
  DB_FILTER_OWNED,
  DB_FILTER_OWNED_REASON,
  DB_FILTER_TOGGLE,
  DB_FILTERS,
  DB_RESULT_COUNT,
  DB_SEARCH,
  DB_SIDEBAR,
  DB_SORT,
  DB_SORT_DIR,
  DB_WINRATE_NOTICE,
  DB_WINRATE_RETRY,
  DECK_CARDS,
  DECK_CLASSES,
  DECK_COMPARE_SELECT,
  DECK_COUNT,
  DECK_CURVE,
  DECK_DROP,
  DECK_STATUS,
  deckCardId,
  filterClassId,
  filterCostId,
  filterKeywordId,
  filterOwnershipId,
  filterRarityId,
  filterSetId,
  filterTagId,
  filterTypeId,
  addPoolId,
} from "./testids.ts";
import { rulePairs } from "../../test/cssSheet.ts";

// #7190: the deck editor's pool is virtual (#2334), so the page's layout is mocked as
// PoolGrid.virtual.test.tsx does it. No layout (the default) mounts every card, as jsdom
// does without the mock, so every other test in this file reads the whole pool.
const editorLayout = vi.hoisted(() => ({
  shape: null as PoolShape | null,
  band: { top: 0, bottom: 300 } as PoolBand,
}));

vi.mock("./poolWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./poolWindow.ts")>()),
  clippingBoxes: () => [],
  readShape: () => editorLayout.shape,
  readBand: () => editorLayout.band,
}));

// The inline catalog (the same shape as filters.test.ts's, restated so each file stands alone)

type DefInput = {
  id: string;
  index: string;
  name: string;
  type: CardType;
  rarity: Rarity;
  cost: CardCost;
  tags?: Tag[];
  token?: boolean;
  base?: Partial<CardFace>;
  radiant?: Partial<CardFace>;
};

function def(input: DefInput): CardDef {
  return {
    id: input.id,
    index: input.index,
    name: input.name,
    set: "Core",
    type: input.type,
    tags: input.tags ?? [],
    rarity: input.rarity,
    token: input.token ?? false,
    cost: input.cost,
    base: { keywords: [], text: "", ...input.base },
    radiant: { keywords: [], text: "", ...input.radiant },
  };
}

const DEFS: CardDef[] = [
  def({ id: "x-01", index: "1", name: "Acorn Scout", type: "Unit", tags: ["Human"], rarity: "Common", cost: 0,
    base: { attack: 1, health: 1 }, radiant: { attack: 20, health: 20 } }),
  def({ id: "x-02", index: "2", name: "Bramble Cat", type: "Unit", tags: ["Felinor"], rarity: "Rare", cost: 1,
    base: { attack: 2, health: 3, keywords: [{ kind: "Taunt" }], text: "Taunt" },
    radiant: { attack: 4, health: 6, keywords: [{ kind: "Taunt" }, { kind: "Lifesteal" }], text: "Plus Lifesteal" } }),
  def({ id: "x-03", index: "3", name: "Cinder Wave", type: "Spell", tags: ["Call to Chaos"], rarity: "Epic", cost: 6,
    base: { text: "Deal 3 damage to every unit" }, radiant: { text: "Deal 6 damage to every unit" } }),
  def({ id: "x-04", index: "4", name: "Deep Void", type: "Unit", rarity: "Mythic", cost: 100,
    base: { attack: 10, health: 10, text: "Cry: exile every other permanent" },
    radiant: { attack: 10, health: 10, keywords: [{ kind: "Charge" }], text: "Plus Charge" } }),
  def({ id: "x-05", index: "5", name: "Echo Market", type: "Field Spell", tags: ["Fruit"], rarity: "Legendary", cost: "X",
    base: { text: "Draw X cards" }, radiant: { text: "Draw X cards, then gain a Banana" } }),
  def({ id: "x-06", index: "6", name: "Fuse Box", type: "Trap", tags: ["KY"], rarity: "Common", cost: { base: 2, embiggen: 4 },
    base: { text: "When an enemy attacks: deal 2 (paid 4: deal 5)" }, radiant: { text: "Deal 4 (paid 4: deal 10)" } }),
  def({ id: "x-07", index: "7", name: "Grove Ward", type: "Field Trap", tags: ["CN", "Human"], rarity: "Rare",
    cost: { base: 3, embiggen: 5 },
    base: { text: "Your units have Lifesteal" }, radiant: { text: "Your units have Lifesteal and Rush" } }),
  def({ id: "x-08", index: "8", name: "Hollow Squire", type: "Unit", tags: ["Quickdraw"], rarity: "Epic", cost: 3,
    base: { attack: 5, health: 2, keywords: [{ kind: "Rush" }], text: "Rush" },
    radiant: { attack: 10, health: 4, keywords: [{ kind: "Charge" }], text: "Charge" } }),
  def({ id: "x-09", index: "9", name: "Iron Sentry", type: "Unit", tags: ["Human"], rarity: "Common", cost: 2,
    base: { attack: 0, health: 8, keywords: [{ kind: "Armor", n: 2 }], text: "Armor 2" },
    radiant: { attack: 0, health: 16, keywords: [{ kind: "Armor", n: 4 }], text: "Armor 4" } }),
  def({ id: "x-10", index: "100", name: "Mirror Twin", type: "Unit", rarity: "Common", cost: 4,
    base: { attack: 4, health: 4, text: "Reflects light" },
    radiant: { attack: 8, health: 8, keywords: [{ kind: "Divine Shield" }], text: "Reflects more light" } }),
  def({ id: "x-11", index: "12", name: "mirror twin", type: "Unit", rarity: "Common", cost: 4,
    base: { attack: 4, health: 4, keywords: [{ kind: "Poisonous" }], text: "Reflects light" },
    radiant: { attack: 8, health: 8, text: "Reflects more light" } }),
  def({ id: "x-t1", index: "T-1", name: "Sprout Token", type: "Unit", tags: ["Token"], rarity: "Token", token: true, cost: 1,
    base: { attack: 1, health: 1 }, radiant: { attack: 2, health: 2 } }),
];

const SNAPSHOT: CatalogSnapshot = {
  version: "polish-6-browse",
  cards: Object.fromEntries(DEFS.map((d) => [d.id, d])),
};

const UNOWNED = "x-09";

/** Everything but x-09, the token included. */
const COLLECTION: Collection = Object.fromEntries(DEFS.filter((d) => d.id !== UNOWNED).map((d) => [d.id, 1]));

const NON_TOKEN_IDS: readonly string[] = DEFS.filter((d) => !d.token).map((d) => d.id);

/** Hand-worked orders over every non-token card; see filters.test.ts for the reasoning. */
const SORTED: Record<SortKey, { asc: string[]; desc: string[] }> = {
  cost: {
    asc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
    desc: ["x-05", "x-04", "x-03", "x-11", "x-10", "x-07", "x-08", "x-06", "x-09", "x-02", "x-01"],
  },
  name: {
    asc: ["x-01", "x-02", "x-03", "x-04", "x-05", "x-06", "x-07", "x-08", "x-09", "x-11", "x-10"],
    desc: ["x-11", "x-10", "x-09", "x-08", "x-07", "x-06", "x-05", "x-04", "x-03", "x-02", "x-01"],
  },
  rarity: {
    asc: ["x-01", "x-06", "x-09", "x-11", "x-10", "x-02", "x-07", "x-08", "x-03", "x-05", "x-04"],
    desc: ["x-04", "x-05", "x-08", "x-03", "x-02", "x-07", "x-01", "x-06", "x-09", "x-11", "x-10"],
  },
  attack: {
    asc: ["x-09", "x-01", "x-02", "x-11", "x-10", "x-08", "x-04", "x-06", "x-07", "x-03", "x-05"],
    desc: ["x-04", "x-08", "x-11", "x-10", "x-02", "x-01", "x-09", "x-06", "x-07", "x-03", "x-05"],
  },
  health: {
    asc: ["x-01", "x-08", "x-02", "x-11", "x-10", "x-09", "x-04", "x-06", "x-07", "x-03", "x-05"],
    desc: ["x-04", "x-09", "x-11", "x-10", "x-02", "x-08", "x-01", "x-06", "x-07", "x-03", "x-05"],
  },
  type: {
    asc: ["x-01", "x-02", "x-09", "x-08", "x-11", "x-10", "x-04", "x-03", "x-05", "x-06", "x-07"],
    desc: ["x-07", "x-06", "x-05", "x-03", "x-01", "x-02", "x-09", "x-08", "x-11", "x-10", "x-04"],
  },
  winRate: {
    asc: ["x-01", "x-02", "x-03", "x-04", "x-05", "x-06", "x-07", "x-08", "x-09", "x-11", "x-10"],
    desc: ["x-01", "x-02", "x-03", "x-04", "x-05", "x-06", "x-07", "x-08", "x-09", "x-11", "x-10"],
  },
  // Issue #3734: every fixture card is Core and no patch added one, so both tie and the cost order stands (filters.test.ts).
  set: {
    asc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
    desc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
  },
  newest: {
    asc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
    desc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
  },
};

function owned(ids: readonly string[]): string[] {
  return ids.filter((id) => id !== UNOWNED);
}

const DEFAULT_ORDER = owned(SORTED.cost.asc);

function card(id: string): CardDef {
  const found = SNAPSHOT.cards[id];
  if (found === undefined) throw new Error(`inline catalog has no ${id}`);
  return found;
}


// Harness: one deck open in the workshop, and optionally other saved decks to compare with

const OPEN = "deck-open";
const OPEN_NAME = "Aggro";
const OTHER = "deck-other";
const OTHER_NAME = "Control";

type MountOptions = {
  collection?: Collection | null;
  /** Other saved decks, after the open one. */
  others?: { id: string; name: string; cards: readonly string[] }[];
  api?: DeckSyncApi;
  catalog?: CatalogSnapshot;
  clock?: ReturnType<typeof manualClock>;
};

function mount(cards: readonly string[] = [], options: MountOptions = {}): void {
  const shown = options.catalog ?? SNAPSHOT;
  const others = (options.others ?? []).map((deck, index) => savedDeck(deck.id, deck.name, deck.cards, index + 2));
  render(
    <DeckWorkshop
      catalog={shown}
      collection={options.collection === undefined ? COLLECTION : options.collection}
      // #7340: the server's answer carries the shown catalog's version, as in a workshop in sync
      // with its server; a stale one would stop the saves these tests assert.
      data={decksResponse([savedDeck(OPEN, OPEN_NAME, cards, 1), ...others], [], shown.version)}
      profileId="browse"
      api={options.api ?? quietDeckApi()}
      storage={null}
      {...(options.clock === undefined ? {} : { clock: options.clock })}
      initialOpen={{ kind: "deck", id: OPEN }}
    />,
  );
}

/** Compares the open deck with the other saved deck `id` (R251). */
function compareWith(id: string): void {
  fireEvent.change(screen.getByTestId(DECK_COMPARE_SELECT), { target: { value: `deck:${id}` } });
}

function poolOrder(): string[] {
  const pool = screen.getByTestId("card-pool");
  return Array.from(pool.querySelectorAll<HTMLElement>(".db-item")).map((item) => item.getAttribute("data-card") ?? "");
}

function poolCard(id: string): HTMLElement {
  return screen.getByTestId(`card-pool-${id}`);
}

function tileOrder(): string[] {
  const list = screen.getByTestId(DECK_CARDS);
  return Array.from(list.querySelectorAll<HTMLElement>(".db-tile")).map((tile) => tile.getAttribute("data-card") ?? "");
}

function expectCount(n: number): void {
  expect(poolOrder()).toHaveLength(n);
  expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(n));
}

function search(query: string): void {
  fireEvent.change(screen.getByTestId(DB_SEARCH), { target: { value: query } });
}

function sortBy(key: SortKey, dir: "asc" | "desc"): void {
  fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: key } });
  const toggle = screen.getByTestId(DB_SORT_DIR);
  if (toggle.getAttribute("data-dir") !== dir) fireEvent.click(toggle);
  expect(toggle).toHaveAttribute("data-dir", dir);
}

function curve(): { bucket: string | null; count: number }[] {
  const root = screen.getByTestId(DECK_CURVE);
  return Array.from(root.querySelectorAll<HTMLElement>(".db-bar")).map((bar) => ({
    bucket: bar.getAttribute("data-bucket"),
    count: Number(bar.getAttribute("data-count")),
  }));
}

function shownL5(): string[] {
  return screen.queryAllByTestId("loadout-error-L5").map((node) => node.textContent ?? "");
}

function openInspectOverlays(): string[] {
  return [INSPECT_HOVER, INSPECT_SHEET, INSPECT_DETAIL].flatMap((id) => screen.queryAllByTestId(id).map(() => id));
}

function detailName(): string {
  const base = within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(INSPECT_FACE_BASE);
  return base.querySelector(".card-name")?.textContent ?? "";
}

function pointer(pointerType: "mouse" | "touch"): PointerEventInit {
  return { pointerType, clientX: 40, clientY: 40, pointerId: 1, isPrimary: true, button: 0 };
}

/** A contextmenu as Chrome sends it. Returns false when the native menu was prevented. */
function contextMenu(element: Element, pointerType: "mouse" | "touch"): boolean {
  const win = document.defaultView;
  if (win === null) throw new Error("jsdom has a window");
  return fireEvent(
    element,
    new win.PointerEvent("contextmenu", { bubbles: true, cancelable: true, pointerType, button: 2, clientX: 40, clientY: 40 }),
  );
}

function advance(ms: number): void {
  act(() => {
    vi.advanceTimersByTime(ms);
  });
}

const HERE = dirname(fileURLToPath(import.meta.url));

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.clearAllTimers();
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
  resetLocaleForTests();
});

describe("R10929000 classes in the deck builder", () => {
  it("R10929000 the deck builder filters by class and shows the deck's count by class", () => {
    const cards = ["core-001", "core-002", "core-004", "core-005", "core-006"];
    const catalog: CatalogSnapshot = {
      version: "classes",
      cards: Object.fromEntries(Object.entries(CORE_CATALOG).filter(([id]) => cards.includes(id))),
    };
    mount(cards, { catalog, collection: null });
    const counts = Array.from(screen.getByTestId(DECK_CLASSES).querySelectorAll("li")).map((item) => [
      item.getAttribute("data-class"),
      item.getAttribute("data-count"),
    ]);
    expect(counts).toEqual([["Warlord", "1"], ["Hustler", "2"], ["Neutral", "2"]]);

    const hustler = screen.getByTestId(filterClassId("Hustler"));
    expect(hustler).toHaveTextContent("Hustler");
    fireEvent.click(hustler);
    expect(poolOrder()).toEqual(["core-004", "core-006"]);
    fireEvent.click(hustler);
    expect(hustler).toHaveAttribute("aria-pressed", "mixed");
    expect([...poolOrder()].sort()).toEqual(["core-001", "core-002", "core-005"]);
  });
});

describe("the pool grid (B30)", () => {
  it("B30 the pool is a grid of div.db-item, each with the card-pool button holding the base CardFace and a sibling db-add button", () => {
    mount();
    const pool = screen.getByTestId("card-pool");
    const items = Array.from(pool.querySelectorAll<HTMLElement>(".db-item"));
    expect(items.map((item) => item.tagName)).toEqual(DEFAULT_ORDER.map(() => "DIV"));

    for (const item of items) {
      const id = item.getAttribute("data-card") ?? "";
      const def = card(id);
      const button = within(item).getByTestId(`card-pool-${id}`);
      expect(button.tagName, id).toBe("BUTTON");
      expect(button).toHaveClass("db-card");
      expect(button).toHaveAttribute("data-card", id);
      const label = button.getAttribute("aria-label") ?? "";
      expect(label.startsWith(`${def.name}, `), id).toBe(true);
      expect(label, id).toContain(def.type);
      expect(label, id).toContain(def.rarity);
      expect(label.endsWith("Show details"), id).toBe(true);

      const face = button.querySelector(".cf");
      expect(face, `${id} has a CardFace`).not.toBeNull();
      expect(face).toHaveAttribute("data-layout", "full");
      expect(face).not.toHaveAttribute("data-radiant-face");
      expect(face?.querySelector(".card-name")).toHaveTextContent(def.name);

      const add = within(item).getByTestId(addPoolId(id));
      expect(add.tagName).toBe("BUTTON");
      expect(add).toHaveClass("db-add");
      expect(add).toHaveAttribute("aria-label", `Add ${def.name} to ${OPEN_NAME}`);
      expect(button.contains(add), "a sibling, never a button inside a button").toBe(false);
    }
  });

  it("B35 the deck sidebar comes before the browse column in the DOM, as the phone draws it first", () => {
    mount();
    const sidebar = screen.getByTestId(DB_SIDEBAR);
    const pool = screen.getByTestId("card-pool");
    // Focus and reading order follow the DOM: the deck before 100 pool cards.
    expect(sidebar.compareDocumentPosition(pool) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const css = readFileSync(join(HERE, "deckbuilder.css"), "utf8");
    // The desktop grid still puts the sidebar on the right by area name, whatever the DOM order.
    expect(css).toMatch(/grid-template-areas:\s*"browse sidebar"/);
  });

  it("B30 the testids and data attributes hold on a full deck", () => {
    const deck = legalDecks()[0] ?? [];
    mount(deck, { catalog: fixtureCatalog(), collection: fixtureCollection() });
    expect(screen.getByTestId(DECK_COUNT)).toHaveAttribute("data-count", String(DECK_SIZE));
    expect(screen.getByTestId(DECK_DROP)).toBeInTheDocument();
    expect(screen.getByTestId(DECK_CARDS)).toBeInTheDocument();
    for (const id of deck) {
      expect(screen.getByTestId(deckCardId(id))).toHaveAttribute("data-card", id);
      expect(screen.getByTestId(`card-pool-${id}`)).toHaveAttribute("data-in-deck", "true");
      expect(screen.getByTestId(`card-pool-${id}`)).toHaveAttribute("data-legal", "false");
    }
    expect(screen.getByTestId("loadout-errors")).toHaveAttribute("data-count", "0");
    expect(screen.getByTestId("deck-verdict")).toHaveAttribute("data-ready", "true");
  });

  it("B30 deckbuilder.css declares nothing sticky or fixed that takes the pointer, so Cypress can reach every target", () => {
    const css = readFileSync(join(HERE, "deckbuilder.css"), "utf8");
    const bare = css.replace(/\/\*[\s\S]*?\*\//g, "");
    const rules = rulePairs(bare).map(([selector, body]) => ({ selector: selector.trim(), body }));
    // The one sticky element is the sidebar of a phone on its side, in its own grid column, so it
    // never lies over a pool card Cypress scrolls to the top of the viewport.
    const sticky = rules.filter((rule) => /position\s*:\s*sticky/.test(rule.body));
    expect(sticky.map((rule) => rule.selector)).toEqual([".db-sidebar"]);
    const landscape = /@media \(min-width: 761px\) and \(max-height: 500px\) \{([\s\S]*?)\n\}/.exec(bare)?.[1] ?? "";
    expect(landscape).toMatch(/\.db-sidebar\s*\{[^}]*position\s*:\s*sticky/);
    // The fixed element is, while a card is dragged to the deck (DeckDrag.tsx, R3734001), its ghost, blind to the
    // pointer, so elementFromPoint (what Cypress asks before a click) never returns it.
    const fixed = rules.filter((rule) => /position\s*:\s*fixed/.test(rule.body));
    expect(fixed.map((rule) => rule.selector)).toEqual([".db-drag-ghost"]);
    for (const rule of fixed) expect(rule.body).toMatch(/pointer-events\s*:\s*none/);
    // R7325000: the status line is a card of the toast stack, and that card (no ✕) is as blind to the pointer.
    const toasts = readFileSync(join(HERE, "../../toast/toast.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const passive = rulePairs(toasts).find(([selector]) => selector.trim() === ".toast[data-passive]");
    expect(passive?.[1]).toMatch(/pointer-events\s*:\s*none/);
  });

  it("B30 workshop.css declares nothing sticky or fixed at all", () => {
    const css = readFileSync(join(HERE, "workshop.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    expect(css).not.toMatch(/position\s*:\s*(sticky|fixed)/);
  });

  it("B35 a deck tile's focus ring is drawn inside the tile, where the scrolling list cannot clip it", () => {
    // The list scrolls (overflow-y: auto clips both axes) and its tiles fill its width, so a ring
    // outside the tile was cut to a hairline top and bottom.
    const css = readFileSync(join(HERE, "deckbuilder.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const focus = /\.db-tile:focus-visible\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(focus).toMatch(/outline\s*:/);
    const offset = /outline-offset\s*:\s*(-?\d+(?:\.\d+)?)px/.exec(focus)?.[1];
    expect(offset, "outline-offset").toBeDefined();
    expect(Number(offset) + 2, "a 2px ring sits wholly inside the tile").toBeLessThanOrEqual(0);
  });
});

// B31: filters
describe("filtering (B31)", () => {
  it("B31 every set, cost, type, tag and rarity chip is a toggle button with aria-pressed, inside db-filters", () => {
    mount();
    const filters = screen.getByTestId(DB_FILTERS);
    const ids = [
      ...FILTER_SETS.map(filterSetId),
      ...COST_BUCKETS.map(filterCostId),
      ...FILTER_TYPES.map(filterTypeId),
      ...DECK_CHIP_TAGS.map(filterTagId),
      ...FILTER_RARITIES.map(filterRarityId),
    ];
    expect(ids).toHaveLength(FILTER_SETS.length + 8 + 5 + DECK_CHIP_TAGS.length + 5);
    for (const id of ids) {
      const chip = within(filters).getByTestId(id);
      expect(chip.tagName, id).toBe("BUTTON");
      expect(chip, id).toHaveAttribute("aria-pressed", "false");
    }

    const chip = within(filters).getByTestId(filterCostId("6+"));
    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "mixed");
    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "false");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });

  it("R5528000 clicking a chip three times cycles off, include, exclude, off", () => {
    mount();
    const chip = screen.getByTestId(filterTagId("Human"));
    expect(chip).toHaveAttribute("aria-pressed", "false");

    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "true");
    expect(poolOrder()).toEqual(["x-01", "x-07"]);

    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "mixed");
    expect(chip.getAttribute("title")).toContain("Excluding");
    expect(chip.getAttribute("aria-label")).toContain("Excluding");
    expect(poolOrder()).toEqual(DEFAULT_ORDER.filter((id) => id !== "x-01" && id !== "x-07"));

    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "false");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });

  it("R5528000 Clear filters turns an excluded chip off and brings its cards back", () => {
    mount();
    const chip = screen.getByTestId(filterTagId("Human"));
    fireEvent.click(chip);
    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-pressed", "mixed");
    expect(poolOrder()).toEqual(DEFAULT_ORDER.filter((id) => id !== "x-01" && id !== "x-07"));

    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    expect(chip).toHaveAttribute("aria-pressed", "false");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
    expectCount(DEFAULT_ORDER.length);
  });

  it("B31 db-filters holds the search, the owned checkbox, the sort, the clear button and the count", () => {
    mount();
    const filters = screen.getByTestId(DB_FILTERS);
    for (const id of [DB_SEARCH, DB_FILTER_OWNED, DB_SORT, DB_SORT_DIR, DB_FILTER_CLEAR, DB_RESULT_COUNT]) {
      expect(within(filters).getByTestId(id), id).toBeInTheDocument();
    }
  });

  it("B31 the count matches the pool from the start", () => {
    mount();
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
    expectCount(DEFAULT_ORDER.length);
    expect(screen.queryByTestId(DB_EMPTY)).toBeNull();
  });

  it("B31 groups AND together", () => {
    mount();
    fireEvent.click(screen.getByTestId(filterCostId("3")));
    fireEvent.click(screen.getByTestId(filterTypeId("Unit")));
    expect(poolOrder()).toEqual(["x-08"]);

    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    fireEvent.click(screen.getByTestId(filterTagId("Human")));
    fireEvent.click(screen.getByTestId(filterRarityId("Rare")));
    expect(poolOrder()).toEqual(["x-07"]);
  });

  it("R5528000 the deck builder's Filters toggle leaves the cost chips out of its count", () => {
    mount();
    const toggle = screen.getByTestId(DB_FILTER_TOGGLE);
    expect(toggle.textContent).toBe("Filters");
    fireEvent.click(screen.getByTestId(filterCostId("3")));
    expect(screen.getByTestId(filterCostId("3"))).toHaveAttribute("aria-pressed", "true");
    expect(toggle.textContent).toBe("Filters");
    expect(toggle).toHaveAttribute("data-active", "false");
    fireEvent.click(screen.getByTestId(filterCostId("3")));
    expect(screen.getByTestId(filterCostId("3"))).toHaveAttribute("aria-pressed", "mixed");
    expect(toggle.textContent).toBe("Filters");
    expect(toggle).toHaveAttribute("data-active", "false");
  });

  it("B31 a filter nothing passes empties the pool, shows db-empty and counts 0", () => {
    mount();
    fireEvent.click(screen.getByTestId(filterCostId("5")));
    expect(poolOrder()).toEqual([]);
    expect(screen.getByTestId(DB_EMPTY)).toBeInTheDocument();
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "0");
  });

  it("B31 db-filter-clear restores the default filter", () => {
    mount();
    fireEvent.click(screen.getByTestId(filterCostId("6+")));
    fireEvent.click(screen.getByTestId(filterTagId("Call to Chaos")));
    search("cinder");
    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(poolOrder()).toEqual(["x-03"]);

    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
    expect(screen.getByTestId(filterCostId("6+"))).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(filterTagId("Call to Chaos"))).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(DB_SEARCH)).toHaveValue("");
    expect(screen.getByTestId(DB_FILTER_OWNED)).toBeChecked();
    expect(screen.queryByTestId(DB_EMPTY)).toBeNull();
  });

  it("B31 filters and sort start from the defaults on every mount: nothing is persisted", () => {
    mount();
    fireEvent.click(screen.getByTestId(filterCostId("6+")));
    sortBy("name", "desc");
    cleanup();

    mount();
    expect(screen.getByTestId(filterCostId("6+"))).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(DB_SORT)).toHaveValue("cost");
    expect(screen.getByTestId(DB_SORT_DIR)).toHaveAttribute("data-dir", "asc");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });
});

// B32: search
describe("searching (B32)", () => {
  it("B32 every term must occur: 'field trap' finds the Field Trap only", () => {
    mount();
    search("field trap");
    expect(poolOrder()).toEqual(["x-07"]);
    expectCount(1);
  });

  it("B32 a query nothing matches shows db-empty", () => {
    mount();
    search("zzz");
    expectCount(0);
    expect(screen.getByTestId(DB_EMPTY)).toBeInTheDocument();
  });

  it("B32 clearing the search brings the pool back", () => {
    mount();
    search("zzz");
    search("");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });
});

// B33: owned
describe("the owned filter (B33)", () => {
  it("B33 is checked by default and limits the pool to owned cards", () => {
    mount();
    const box = screen.getByTestId(DB_FILTER_OWNED);
    expect(box).toBeChecked();
    expect(box).toBeEnabled();
    expect(screen.queryByTestId(`card-pool-${UNOWNED}`)).toBeNull();
    for (const id of poolOrder()) expect(poolCard(id), id).toHaveAttribute("data-owned", "true");
  });

  it("B33 unchecked, it shows every non-token card and marks the unowned one data-owned=false", () => {
    mount();
    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(screen.getByTestId(DB_FILTER_OWNED)).not.toBeChecked();
    expect(poolOrder()).toEqual(SORTED.cost.asc);
    expect(poolOrder()).toHaveLength(NON_TOKEN_IDS.length);
    expect(poolCard(UNOWNED)).toHaveAttribute("data-owned", "false");
    for (const id of owned(NON_TOKEN_IDS)) expect(poolCard(id), id).toHaveAttribute("data-owned", "true");
  });

  it("B33 the + still adds an unowned card, and the validator's L5 sentence appears", () => {
    mount();
    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(poolCard(UNOWNED).getAttribute("aria-label")).toContain("not in your collection");
    fireEvent.click(screen.getByTestId(addPoolId(UNOWNED)));
    expect(screen.getByTestId(deckCardId(UNOWNED))).toBeInTheDocument();

    const verdict = validateDeck({ deck: { name: OPEN_NAME, cards: [UNOWNED] }, catalog: SNAPSHOT, collection: COLLECTION });
    const want = verdict.ok ? [] : verdict.errors.filter((e) => e.rule === "L5").map((e) => e.message);
    expect(want, "the draft really breaks L5").toHaveLength(1);
    expect(shownL5()).toEqual(want);
  });

  it("B33 with no collection the checkbox is disabled, every non-token card shows, and no data-owned is rendered", () => {
    mount([], { collection: null });
    expect(screen.getByTestId(DB_FILTER_OWNED)).toBeDisabled();
    expect(poolOrder()).toEqual(SORTED.cost.asc);
    for (const id of NON_TOKEN_IDS) expect(poolCard(id), id).not.toHaveAttribute("data-owned");

    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(screen.getByTestId(DB_FILTER_OWNED)).toBeDisabled();
    expect(poolOrder()).toEqual(SORTED.cost.asc);
  });

  it("B33 with no collection the disabled box names why, on hover and in a visible note", () => {
    mount([], { collection: null });
    const box = screen.getByTestId(DB_FILTER_OWNED);
    expect(box).toBeDisabled();
    const label = box.closest("label");
    expect(label?.getAttribute("title")).toContain("didn't load");
    const note = screen.getByTestId(DB_FILTER_OWNED_REASON);
    expect(note).toHaveTextContent("didn't load");
    expect(box).toHaveAttribute("aria-describedby", note.getAttribute("id"));
    cleanup();

    mount();
    expect(screen.getByTestId(DB_FILTER_OWNED)).toBeEnabled();
    expect(screen.queryByTestId(DB_FILTER_OWNED_REASON)).toBeNull();
  });

  it("B33 turning the owned filter back on hides the unowned card again", () => {
    mount();
    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(poolOrder()).toContain(UNOWNED);
    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(screen.getByTestId(DB_FILTER_OWNED)).toBeChecked();
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });

  it("B33 a search for an unowned card finds it only once the owned filter is off", () => {
    mount();
    search("iron");
    expectCount(0);
    fireEvent.click(screen.getByTestId(DB_FILTER_OWNED));
    expect(poolOrder()).toEqual([UNOWNED]);
  });
});

// B34: sorting
describe("sorting (B34)", () => {
  for (const key of ["cost", "name", "rarity", "attack", "health", "type"] as const) {
    for (const dir of ["asc", "desc"] as const) {
      it(`B34 orders the grid by ${key} ${dir}`, () => {
        mount();
        sortBy(key, dir);
        expect(poolOrder()).toEqual(owned(SORTED[key][dir]));
      });
    }
  }

  it("B34 the direction toggles back to ascending", () => {
    mount();
    const toggle = screen.getByTestId(DB_SORT_DIR);
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("data-dir", "desc");
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute("data-dir", "asc");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });

  it("B34 sorting keeps the active filters", () => {
    mount();
    fireEvent.click(screen.getByTestId(filterCostId("3")));
    fireEvent.click(screen.getByTestId(filterCostId("4")));
    sortBy("name", "desc");
    expect(poolOrder()).toEqual(["x-11", "x-10", "x-08", "x-07"]);
  });
});

describe("sorting by win rate (B34)", () => {
  const RATES: Readonly<Record<string, number>> = { "x-04": 0.7, "x-02": 0.6, "x-08": 0.5 };
  /** By win rate, descending: the rated cards, then the rest in tie-break (cost) order. */
  const BY_RATE_DESC = ["x-04", "x-02", "x-08", ...DEFAULT_ORDER.filter((id) => !Object.hasOwn(RATES, id))];

  const okResponse = (): Response =>
    new Response(
      JSON.stringify({ cards: Object.entries(RATES).map(([id, winRate]) => ({ id, winRate, hasEnoughGames: true })) }),
      { status: 200 },
    );
  const OK = (): Promise<Response> => Promise.resolve(okResponse());
  const FAIL = (): Promise<Response> => Promise.reject(new TypeError("Failed to fetch"));
  const AT_REST: StatsLoading = { loading: false, step: 0, steps: 3, elapsedMs: 0, expectedMs: null, loadedAgoMs: null };
  const LOADING: StatsLoading = { loading: true, step: 2, steps: 3, elapsedMs: 40_000, expectedMs: null, loadedAgoMs: null };

  /** Stubs `fetch`: the nth `/api/stats/cards` call gets the nth answer (the last from then on), and
   *  the loading probe reports no active load; nothing else ever answers. */
  function stubStats(...answers: (() => Promise<Response>)[]): () => number {
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/loading") {
          return Promise.resolve(new Response(JSON.stringify(AT_REST), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return new Promise<Response>(() => {});
        const answer = answers[Math.min(asked, answers.length - 1)];
        asked += 1;
        return answer === undefined ? new Promise<Response>(() => {}) : answer();
      }),
    );
    return () => asked;
  }

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("R5449000 B34 asks for the Win % rates again behind its loading notice while the server loads the statistics", async () => {
    let cardReads = 0;
    let loadingReads = 0;
    let finish: (() => void) | undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/loading") {
          loadingReads += 1;
          return Promise.resolve(new Response(JSON.stringify(LOADING), { status: 200 }));
        }
        if (url.pathname !== "/api/stats/cards") return new Promise<Response>(() => {});
        cardReads += 1;
        if (cardReads === 1) return FAIL();
        return new Promise<Response>((resolve) => {
          finish = () => resolve(okResponse());
        });
      }),
    );

    mount();
    sortBy("winRate", "desc");

    await waitFor(() => expect(cardReads).toBe(2));
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "loading");
    expect(screen.queryByTestId(DB_WINRATE_RETRY)).toBeNull();
    expect(screen.queryByRole("progressbar")).toBeNull();
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
    expect(loadingReads).toBe(1);

    await act(async () => {
      if (finish === undefined) throw new Error("The repeated Win % read has not started");
      finish();
    });
    await waitFor(() => expect(poolOrder()).toEqual(BY_RATE_DESC));
    expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
    expect(cardReads).toBe(2);
  });

  it("B34 a failed win-rate fetch says so over the pool, offers a retry, and keeps cost order", async () => {
    const asked = stubStats(FAIL);
    mount();
    sortBy("winRate", "desc");
    await screen.findByTestId(DB_WINRATE_RETRY);
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "failed");
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveTextContent("Win rates didn't load");
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
    expect(asked()).toBe(1);
  });

  it("B34 Retry asks again, and the pool sorts by win rate once it answers", async () => {
    const asked = stubStats(FAIL, OK);
    mount();
    sortBy("winRate", "desc");
    fireEvent.click(await screen.findByTestId(DB_WINRATE_RETRY));
    await waitFor(() => {
      expect(poolOrder()).toEqual(BY_RATE_DESC);
    });
    expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
    expect(asked()).toBe(2);
  });

  it("B34 the failed win-rates retry reads \"Try again\" and holds a stated wait", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
    try {
      const limited = (): Promise<Response> =>
        Promise.resolve(
          new Response(
            JSON.stringify({ error: { code: "rate_limited", message: "Slow down.", details: { retryAfterMs: 5_000 } } }),
            { status: 429 },
          ),
        );
      const asked = stubStats(limited, OK);
      mount();
      sortBy("winRate", "desc");

      const retry = await screen.findByTestId(DB_WINRATE_RETRY);
      expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "failed");
      expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveTextContent("Win rates didn't load");
      expect(poolOrder()).toEqual(DEFAULT_ORDER);
      expect(retry).toHaveClass("link-button");
      expect(retry).toBeDisabled();
      expect(retry).toHaveTextContent(/Try again in \d+ s/);

      await act(async () => {
        await vi.advanceTimersByTimeAsync(5_000);
      });
      const open = screen.getByTestId(DB_WINRATE_RETRY);
      expect(open).toBeEnabled();
      expect(open).toHaveTextContent("Try again");
      fireEvent.click(open);
      expect(asked()).toBe(2);
      await screen.findByTestId(poolRateId("x-04"));
      expect(poolOrder()).toEqual(BY_RATE_DESC);
      expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("B34 sorting by win rate says the rates are loading, then sorts by them with no notice", async () => {
    const asked = stubStats(OK);
    mount();
    sortBy("winRate", "desc");
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "loading");
    expect(screen.queryByTestId(DB_WINRATE_RETRY)).toBeNull();
    await waitFor(() => {
      expect(poolOrder()).toEqual(BY_RATE_DESC);
    });
    expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
    expect(asked()).toBe(1);
  });

  const mixedResponse = (): Response =>
    new Response(
      JSON.stringify({
        cards: [
          { id: "x-04", winRate: 0.7, hasEnoughGames: true },
          { id: "x-02", winRate: 0.6, hasEnoughGames: true },
          { id: "x-08", winRate: 0.5, hasEnoughGames: false },
          { id: "x-06", winRate: null, hasEnoughGames: true },
        ],
      }),
      { status: 200 },
    );
  const badges = (): NodeListOf<Element> => document.querySelectorAll(".db-rate");

  it("R6124000 B34 with the rates in, each pool card wears its rate from the map that sorts it", async () => {
    stubStats(() => Promise.resolve(mixedResponse()));
    mount();
    sortBy("winRate", "desc");
    await waitFor(() => {
      expect(poolOrder().slice(0, 2)).toEqual(["x-04", "x-02"]);
    });
    expect(screen.getByTestId(poolRateId("x-04"))).toHaveTextContent("70%");
    expect(screen.getByTestId(poolRateId("x-02"))).toHaveTextContent("60%");
    // Too few games, or no rate, or no figures at all: the words, never a number.
    for (const id of ["x-08", "x-06", "x-01"]) {
      const badge = screen.getByTestId(poolRateId(id));
      expect(badge).toHaveTextContent("not enough games");
      expect(badge.textContent).not.toMatch(/\d%/);
      expect(badge).toHaveAttribute("data-enough", "false");
    }
    expect(badges()).toHaveLength(poolOrder().length);
  });

  it("R6124000 B34 while the rates load, no card wears a badge and the pool is in cost order", () => {
    stubStats(() => new Promise<Response>(() => {}));
    mount();
    sortBy("winRate", "desc");
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "loading");
    expect(badges()).toHaveLength(0);
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });

  it("R6124000 B34 after a failed read, no card wears a badge, with the notice and Retry as before", async () => {
    stubStats(FAIL);
    mount();
    sortBy("winRate", "desc");
    await screen.findByTestId(DB_WINRATE_RETRY);
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "failed");
    expect(badges()).toHaveLength(0);
    expect(poolOrder()).toEqual(DEFAULT_ORDER);
  });

  it("R6124000 B34 leaving the Win rate sort takes the badges off", async () => {
    stubStats(() => Promise.resolve(mixedResponse()));
    mount();
    sortBy("winRate", "desc");
    await waitFor(() => {
      expect(badges().length).toBeGreaterThan(0);
    });
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "name" } });
    expect(badges()).toHaveLength(0);
  });

  it("B34 after a failure, leaving the win-rate sort and coming back asks again", async () => {
    const asked = stubStats(FAIL, OK);
    mount();
    sortBy("winRate", "desc");
    await screen.findByTestId(DB_WINRATE_RETRY);
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "name" } });
    expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "winRate" } });
    await waitFor(() => {
      expect(poolOrder()).toEqual(BY_RATE_DESC);
    });
    expect(asked()).toBe(2);
  });

  /** Stubs `fetch` so every card-statistics read answers `read` and the loading probe answers `probe` (once
   *  `gate`, if any, opens); returns how many of each were asked. */
  function stubReads(
    read: () => Promise<Response>,
    probe: () => Promise<Response>,
    gate?: Promise<void>,
  ): { reads: () => number; probes: () => number } {
    let reads = 0;
    let probes = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = new URL(String(input), window.location.origin);
        if (url.pathname === "/api/stats/loading") {
          probes += 1;
          return gate === undefined ? probe() : gate.then(probe);
        }
        if (url.pathname !== "/api/stats/cards") return new Promise<Response>(() => {});
        reads += 1;
        return read();
      }),
    );
    return { reads: () => reads, probes: () => probes };
  }

  const LOADING_ANSWER = (): Promise<Response> => Promise.resolve(new Response(JSON.stringify(LOADING), { status: 200 }));

  it("R5449000 B34 an unreachable read whose loading probe fails says failed with Retry", async () => {
    const { reads, probes } = stubReads(FAIL, FAIL);
    mount();
    sortBy("winRate", "desc");
    await screen.findByTestId(DB_WINRATE_RETRY);
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "failed");
    expect(reads()).toBe(1);
    expect(probes()).toBe(1);
  });

  it("R5449000 B34 a read that fails otherwise says failed with Retry even while the server loads", async () => {
    const { reads, probes } = stubReads(() => Promise.resolve(new Response("{}", { status: 500 })), LOADING_ANSWER);
    mount();
    sortBy("winRate", "desc");
    await screen.findByTestId(DB_WINRATE_RETRY);
    expect(screen.getByTestId(DB_WINRATE_NOTICE)).toHaveAttribute("data-state", "failed");
    expect(reads()).toBe(1);
    expect(probes()).toBe(0);
  });

  it("R5449000 B34 leaving the win-rate sort while the read is being asked again sends no further card-statistics request", async () => {
    let open: () => void = () => {};
    const gate = new Promise<void>((resolve) => {
      open = resolve;
    });
    const { reads, probes } = stubReads(FAIL, LOADING_ANSWER, gate);
    mount();
    sortBy("winRate", "desc");
    await waitFor(() => expect(probes()).toBe(1));
    fireEvent.change(screen.getByTestId(DB_SORT), { target: { value: "name" } });
    await act(async () => {
      open();
      await gate;
    });
    expect(reads()).toBe(1);
    expect(screen.queryByTestId(DB_WINRATE_NOTICE)).toBeNull();
  });
});


// B35: the sidebar
describe("the deck sidebar (B35)", () => {
  it("B35 db-sidebar holds the deck's count against DECK_SIZE and its drop region", () => {
    mount(["x-01", "x-05"]);
    const sidebar = screen.getByTestId(DB_SIDEBAR);
    const count = within(sidebar).getByTestId(DECK_COUNT);
    expect(count).toHaveAttribute("data-count", "2");
    expect(count).toHaveTextContent(`2/${String(DECK_SIZE)}`);
    expect(within(sidebar).getByTestId(DECK_DROP)).toBeInTheDocument();
  });

  it("B35 tiles are ordered by cost then name, each with a cost gem, the name, an art strip and a rarity pip", () => {
    const draft = ["x-05", "x-08", "x-01", "x-07", "x-02"];
    mount(draft);
    expect(tileOrder()).toEqual(["x-01", "x-02", "x-07", "x-08", "x-05"]);

    for (const id of draft) {
      const def = card(id);
      const tile = screen.getByTestId(deckCardId(id));
      expect(tile.tagName).toBe("BUTTON");
      expect(tile).toHaveClass("db-tile");
      expect(tile).toHaveAttribute("data-card", id);
      expect(tile).toHaveAttribute("data-rarity", def.rarity);
      expect(tile.querySelector(".db-tile-cost"), `${id} cost gem`).not.toBeNull();
      expect(tile.querySelector(".db-tile-name")).toHaveTextContent(def.name);
      expect(tile.querySelector(".db-tile-art .cf-art"), `${id} art strip`).toHaveClass("cf-art--strip");
      expect(tile.querySelector(".db-tile-pip")).toHaveAttribute("data-rarity", def.rarity);
    }
  });

  it("B35 a tile's cost gem shows the printed price: the number, X, or an embiggen card's base price", () => {
    // x-01 costs 0, x-04 costs 100, x-05 costs X, x-06 is "2 embiggen 4" and x-07 "3 embiggen 5".
    mount(["x-01", "x-04", "x-05", "x-06", "x-07"]);
    const gem = (id: string): string => screen.getByTestId(deckCardId(id)).querySelector(".db-tile-cost")?.textContent ?? "";
    expect(gem("x-01")).toBe("0");
    expect(gem("x-04")).toBe("100");
    expect(gem("x-05")).toBe("X");
    expect(gem("x-06")).toBe("2");
    expect(gem("x-07")).toBe("3");
  });

  it("B35 a card another deck holds has no tile in this deck's list", () => {
    mount(["x-01"], { others: [{ id: OTHER, name: OTHER_NAME, cards: ["x-02"] }] });
    expect(within(screen.getByTestId(DECK_CARDS)).queryByTestId(deckCardId("x-02"))).toBeNull();
    expect(tileOrder()).toEqual(["x-01"]);
  });

  it("B35 an empty deck shows no tiles", () => {
    mount();
    expect(tileOrder()).toEqual([]);
    expect(screen.getByTestId(DECK_COUNT)).toHaveTextContent(`0/${String(DECK_SIZE)}`);
  });

  it("B35 a save sends the deck in its own order, whatever order the tiles show", async () => {
    const catalog = fixtureCatalog();
    const first = [...(legalDecks()[0] ?? [])].slice(0, DECK_SIZE - 2);
    // Whichever of the fixture order and its reverse is NOT already tile order.
    const draft = deckListOrder(first, catalog).join() === first.join() ? [...first].reverse() : first;
    expect(draft, "the premise: the deck is not in tile order").not.toEqual(deckListOrder(draft, catalog));

    const server = fakeDeckServer();
    const clock = manualClock();
    mount(draft, { catalog, collection: fixtureCollection(), api: server.api, clock });
    expect(tileOrder()).toEqual(deckListOrder(draft, catalog));

    const spare = legalDecks()[1]?.[0] ?? "";
    fireEvent.click(screen.getByTestId(addPoolId(spare)));
    await act(async () => {
      await clock.advance(DECK_AUTOSAVE_DEBOUNCE_MS);
    });
    expect(server.decks.get(OPEN)?.cards).toEqual([...draft, spare]);
  });

  it("R711000 a switch to Chinese and back re-searches the pool and re-orders the deck list in place", async () => {
    const cards = ["core-002", "core-011", "core-004", "core-007", "core-008"];
    mount(cards, {
      catalog: { version: "r711000-browse", cards: CORE_CATALOG },
      collection: Object.fromEntries(cards.map((id) => [id, 1])),
    });
    search(CHINESE["core-002"]?.name ?? "");
    expect(poolOrder()).toEqual([]);
    expect(tileOrder()).toEqual(["core-004", "core-007", "core-008", "core-011", "core-002"]);
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(poolOrder()).toEqual(["core-002"]);
    expect(tileOrder()).toEqual(["core-008", "core-007", "core-004", "core-011", "core-002"]);
    await act(async () => {
      await setLocale("en");
    });
    expect(poolOrder()).toEqual([]);
    expect(tileOrder()).toEqual(["core-004", "core-007", "core-008", "core-011", "core-002"]);
  });
});

// B36: the mana curve
describe("the mana curve (B36)", () => {
  const DECK = ["x-05", "x-08", "x-01", "x-07", "x-02", "x-04", "x-06"];

  it("B36 an empty deck still has all eight bars, each at zero", () => {
    mount();
    const bars = curve();
    expect(bars.map((bar) => bar.bucket)).toEqual([...COST_BUCKETS]);
    expect(bars.every((bar) => bar.count === 0)).toBe(true);
  });

  it("B36 the curve never counts a compared deck's cards", () => {
    mount(["x-01"], { others: [{ id: OTHER, name: OTHER_NAME, cards: ["x-03", "x-04", "x-05"] }] });
    compareWith(OTHER);
    expect(curve().map((bar) => bar.count)).toEqual([1, 0, 0, 0, 0, 0, 0, 0]);
  });

  it("B36 the curve counts the deck's cards per bucket, and follows a card added and a card removed", () => {
    mount(DECK);
    expect(curve().map((bar) => bar.count)).toEqual([1, 1, 1, 2, 0, 0, 1, 1]);
    fireEvent.click(screen.getByTestId(addPoolId("x-03")));
    expect(curve().find((bar) => bar.bucket === "6+")?.count).toBe(2);
    fireEvent.click(screen.getByTestId(deckCardId("x-01")));
    expect(curve().find((bar) => bar.bucket === "0")?.count).toBe(0);
  });
});

// B37: where a card already is
describe("held badges (B37)", () => {
  it("B37 a pool card the open deck holds shows .db-held and data-in-deck, and a card no deck holds shows neither", () => {
    mount(["x-01"]);
    expect(poolCard("x-01")).toHaveAttribute("data-in-deck", "true");
    expect(poolCard("x-01").querySelector(".db-held")).toHaveTextContent("In deck");
    expect(poolCard("x-06")).not.toHaveAttribute("data-in-deck");
    expect(poolCard("x-06")).not.toHaveAttribute("data-unavailable");
    expect(poolCard("x-06").querySelector(".db-held")).toBeNull();
  });

  it("B37 the badge follows a card into the deck and out again", () => {
    mount();
    fireEvent.click(screen.getByTestId(addPoolId("x-06")));
    expect(poolCard("x-06").querySelector(".db-held")).toHaveTextContent("In deck");
    expect(poolCard("x-06").getAttribute("aria-label")).toContain("in this deck");
    fireEvent.click(screen.getByTestId(deckCardId("x-06")));
    expect(poolCard("x-06").querySelector(".db-held")).toBeNull();
  });
});

// B38: inspect in the builder
describe("inspecting in the builder (B38)", () => {
  it("B38 a right-click on a pool card opens inspect-detail for it, prevents the menu and adds nothing", () => {
    mount();
    expect(contextMenu(poolCard("x-02"), "mouse")).toBe(false);
    expect(detailName()).toBe(card("x-02").name);
    expect(screen.queryByTestId(deckCardId("x-02"))).toBeNull();
  });

  it("B38 a click on a pool card opens inspect-detail for it and adds nothing (the brief: a click opens a detail view)", () => {
    mount();
    fireEvent.click(poolCard("x-08"));
    expect(openInspectOverlays()).toEqual([INSPECT_DETAIL]);
    expect(detailName()).toBe(card("x-08").name);
    expect(screen.queryByTestId(deckCardId("x-08"))).toBeNull();
  });

  it("B38 Enter or Space on a focused pool card opens its detail too (it is a button)", () => {
    mount();
    const target = poolCard("x-08");
    target.focus();
    // A button's keyboard activation is a click event in every browser; jsdom leaves that to us.
    fireEvent.click(target, { detail: 0 });
    expect(detailName()).toBe(card("x-08").name);
  });

  it("B38 a touch long-press on a pool card opens inspect-detail, not the sheet, and the click after it adds nothing", () => {
    vi.useFakeTimers();
    mount();
    const target = poolCard("x-02");
    fireEvent.pointerDown(target, pointer("touch"));
    advance(LONG_PRESS_MS);
    fireEvent.pointerUp(target, pointer("touch"));
    expect(openInspectOverlays()).toEqual([INSPECT_DETAIL]);
    expect(detailName()).toBe(card("x-02").name);

    fireEvent.click(target);
    expect(screen.queryByTestId(deckCardId("x-02"))).toBeNull();
  });

  it("B38 db-detail-add puts the card into the open deck", () => {
    mount();
    fireEvent.click(poolCard("x-01"));
    const add = screen.getByTestId(DB_DETAIL_ADD);
    expect(within(screen.getByTestId(INSPECT_DETAIL)).getByTestId(DB_DETAIL_ADD)).toBe(add);
    expect(add).toHaveTextContent(`Add to ${OPEN_NAME}`);
    expect(add).toBeEnabled();
    fireEvent.click(add);
    expect(screen.getByTestId(deckCardId("x-01"))).toBeInTheDocument();
  });

  for (const row of [
    {
      holder: "compared deck",
      cards: [] as readonly string[],
      others: [{ id: OTHER, name: OTHER_NAME, cards: ["x-02"] as readonly string[] }],
      compare: true,
      card: "x-02",
      tiles: 0,
    },
    {
      holder: "open deck",
      cards: ["x-01"] as readonly string[],
      others: [] as { id: string; name: string; cards: readonly string[] }[],
      compare: false,
      card: "x-01",
      tiles: 1,
    },
  ]) {
    it(`B38 db-detail-add is disabled while the ${row.holder} holds the card, and adds nothing`, () => {
      mount(row.cards, { others: row.others });
      if (row.compare) compareWith(OTHER);
      fireEvent.click(poolCard(row.card));
      const add = screen.getByTestId(DB_DETAIL_ADD);
      expect(add).toBeDisabled();
      fireEvent.click(add);
      expect(screen.queryAllByTestId(deckCardId(row.card))).toHaveLength(row.tiles);
    });
  }

  it("B38 the + on a pool card adds it to the open deck and opens nothing", () => {
    mount();
    expect(screen.getByTestId(addPoolId("x-02"))).toHaveAttribute("aria-label", `Add ${card("x-02").name} to ${OPEN_NAME}`);
    fireEvent.click(screen.getByTestId(addPoolId("x-02")));
    expect(screen.getByTestId(deckCardId("x-02"))).toBeInTheDocument();
    expect(openInspectOverlays()).toEqual([]);
  });

  it("B38 the + on a card the deck already holds is marked off and refused, as a drag is", () => {
    mount(["x-02"]);
    const add = screen.getByTestId(addPoolId("x-02"));
    expect(add).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(add);
    expect(screen.getAllByTestId(deckCardId("x-02"))).toHaveLength(1);
    expect(poolCard("x-02")).toHaveAttribute("data-refused", "true");
  });

  it("B38 a card dragged from the pool onto the deck lands in it, with pointer events (R3734001)", () => {
    mount();
    const target = screen.getByTestId(DECK_DROP);
    // jsdom lays nothing out: the deck's box is where the sequence says it is.
    target.getBoundingClientRect = () => ({ left: 100, top: 100, right: 300, bottom: 300, width: 200, height: 200, x: 100, y: 100, toJSON: () => ({}) });
    expect(poolCard("x-06")).not.toHaveAttribute("draggable");
    fireEvent.pointerDown(poolCard("x-06"), { ...pointer("mouse"), clientX: 10, clientY: 10 });
    fireEvent.pointerMove(poolCard("x-06"), { ...pointer("mouse"), clientX: 150, clientY: 150 });
    expect(target).toHaveAttribute("data-drop", "over");
    fireEvent.pointerUp(poolCard("x-06"), { ...pointer("mouse"), clientX: 150, clientY: 150 });
    expect(target).not.toHaveAttribute("data-drop");
    expect(screen.getByTestId(deckCardId("x-06"))).toBeInTheDocument();
  });

  it("B38 resting a mouse on a pool card opens no hover preview", () => {
    vi.useFakeTimers();
    mount();
    fireEvent.pointerEnter(poolCard("x-02"), pointer("mouse"));
    advance(HOVER_DELAY_MS * 2);
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("B38 hovering a deck tile opens inspect-hover, and clicking the tile still removes the card", () => {
    vi.useFakeTimers();
    mount(["x-02"]);
    const tile = screen.getByTestId(deckCardId("x-02"));
    fireEvent.pointerEnter(tile, pointer("mouse"));
    advance(HOVER_DELAY_MS);
    const preview = screen.getByTestId(INSPECT_HOVER);
    expect(preview.querySelector(".card-name")).toHaveTextContent(card("x-02").name);

    fireEvent.pointerLeave(tile, pointer("mouse"));
    fireEvent.click(tile);
    expect(screen.queryByTestId(deckCardId("x-02"))).toBeNull();
    expect(poolCard("x-02")).not.toHaveAttribute("data-in-deck");
  });

  it("R2126000 a deck tile's hover preview shows the I key", () => {
    vi.useFakeTimers();
    mount(["x-02"]);
    fireEvent.pointerEnter(screen.getByTestId(deckCardId("x-02")), pointer("mouse"));
    advance(HOVER_DELAY_MS);
    expect(within(screen.getByTestId(INSPECT_HOVER)).getByTestId(KBD_TESTID)).toHaveTextContent("I");
  });

  it("B38 inspect-close closes the detail", () => {
    mount();
    fireEvent.click(poolCard("x-02"));
    expect(screen.getByTestId(INSPECT_DETAIL)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();
  });

  it("B24 R2617000 a touch held on a deck tile shows its preview while the finger is down, and the click after it does not remove the card", () => {
    vi.useFakeTimers();
    mount(["x-02"]);
    const tile = screen.getByTestId(deckCardId("x-02"));
    fireEvent.pointerDown(tile, pointer("touch"));
    advance(LONG_PRESS_MS);
    expect(openInspectOverlays()).toEqual([INSPECT_HOVER]);
    fireEvent.pointerUp(tile, pointer("touch"));
    expect(openInspectOverlays()).toEqual([]);

    fireEvent.click(tile);
    expect(screen.getByTestId(deckCardId("x-02")), "the swallowed click removed nothing").toBeInTheDocument();
  });

  it("B38 a deck tile says a click removes the card, and a right-click or the I key opens its detail", () => {
    mount(["x-02"]);
    const tile = screen.getByTestId(deckCardId("x-02"));
    expect(tile).toHaveAttribute("aria-label", `Remove ${card("x-02").name} from ${OPEN_NAME}`);
    expect(tile).toHaveAttribute("aria-keyshortcuts", "I");

    expect(contextMenu(tile, "mouse")).toBe(false);
    expect(detailName()).toBe(card("x-02").name);
    fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    expect(screen.queryByTestId(INSPECT_DETAIL)).toBeNull();

    for (const key of [{ key: "i" }, { key: "ContextMenu" }, { key: "F10", shiftKey: true }]) {
      fireEvent.keyDown(tile, key);
      expect(detailName(), key.key).toBe(card("x-02").name);
      fireEvent.click(screen.getByTestId(INSPECT_CLOSE));
    }
    // None of them removed the card; only a click does.
    expect(screen.getByTestId(deckCardId("x-02"))).toBeInTheDocument();
  });

  it("B24 contextmenu during a touch press on a pool card is prevented", () => {
    vi.useFakeTimers();
    mount();
    const target = poolCard("x-02");
    fireEvent.pointerDown(target, pointer("touch"));
    expect(contextMenu(target, "touch")).toBe(false);
    fireEvent.pointerUp(target, pointer("touch"));
  });
});

// The status toast: what the last add or removal did, a card of the toast stack (R7325000)

describe("the deck status line", () => {
  it("B41 R7325000 names each add and removal with the deck's count, is polite, and clears after DECK_STATUS_MS", () => {
    vi.useFakeTimers();
    mount(["x-01"]);
    // There only while it says something.
    expect(screen.queryByTestId(DECK_STATUS)).toBeNull();

    fireEvent.click(screen.getByTestId(addPoolId("x-02")));
    const status = screen.getByTestId(DECK_STATUS);
    expect(status).toHaveAttribute("role", "status");
    expect(status.closest("[aria-live]")).toHaveAttribute("aria-live", "polite");
    // The echo of the player's own act: no ✕, blind to the pointer.
    expect(status).toHaveAttribute("data-passive");
    expect(within(status).queryByRole("button")).toBeNull();
    expect(status).toHaveTextContent(`${card("x-02").name} added · 2/${String(DECK_SIZE)}`);

    fireEvent.click(screen.getByTestId(deckCardId("x-01")));
    expect(screen.getByTestId(DECK_STATUS)).toHaveTextContent(`${card("x-01").name} removed · 1/${String(DECK_SIZE)}`);

    advance(DECK_STATUS_MS);
    expect(screen.queryByTestId(DECK_STATUS)).toBeNull();
  });

  it("says a card the deck holds cannot be added twice", () => {
    mount(["x-02"]);
    fireEvent.click(screen.getByTestId(addPoolId("x-02")));
    expect(screen.getByTestId(DECK_STATUS)).toHaveTextContent(`${card("x-02").name} is already in this deck.`);
  });
});

// Issue #3734: the Collection's grid takes the same bar, with two more groups (R3734000).
describe("the filter bar's Collection groups (issue #3734)", () => {
  function bar(extra: Partial<Parameters<typeof FilterBar>[0]> = {}) {
    const onFilter = vi.fn();
    const onOwnership = vi.fn();
    render(
      <FilterBar
        filter={DEFAULT_FILTER}
        onFilter={onFilter}
        sort={DEFAULT_SORT}
        onSort={() => undefined}
        count={3}
        {...extra}
        {...(extra.ownership === undefined ? {} : { onOwnership })}
      />,
    );
    return { onFilter, onOwnership };
  }

  it("R3734000 shows keyword and ownership chips only when it is given them", () => {
    bar();
    expect(screen.queryByTestId(filterKeywordId("Taunt"))).toBeNull();
    expect(screen.queryByTestId(filterOwnershipId("owned"))).toBeNull();
    expect(screen.getByTestId(DB_FILTER_OWNED)).toBeInTheDocument();
    cleanup();
    bar({ keywords: ["Taunt", "Rush"], ownership: "all" });
    expect(screen.getByTestId(filterKeywordId("Taunt"))).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(filterKeywordId("Rush"))).toBeInTheDocument();
    expect(screen.getByTestId(filterOwnershipId("all"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(filterOwnershipId("owned"))).toHaveAttribute("aria-pressed", "false");
    expect(screen.getByTestId(filterOwnershipId("missing"))).toBeInTheDocument();
    // The chips stand in for the box.
    expect(screen.queryByTestId(DB_FILTER_OWNED)).toBeNull();
  });

  it("R3734000 a keyword chip toggles filter.keywords, an ownership chip reports its view and Clear resets both", () => {
    const { onFilter, onOwnership } = bar({ keywords: ["Taunt"], ownership: "owned" });
    fireEvent.click(screen.getByTestId(filterKeywordId("Taunt")));
    expect(onFilter).toHaveBeenLastCalledWith({ ...DEFAULT_FILTER, keywords: new Set(["Taunt"]) });
    fireEvent.click(screen.getByTestId(filterOwnershipId("missing")));
    expect(onOwnership).toHaveBeenLastCalledWith("missing");
    fireEvent.click(screen.getByTestId(DB_FILTER_CLEAR));
    expect(onFilter).toHaveBeenLastCalledWith(DEFAULT_FILTER);
    expect(onOwnership).toHaveBeenLastCalledWith("all");
  });

  it("R3734000 the toolbar part is the search, the sort, the count and Clear alone, and the chips part every chip row, open, with no fold", () => {
    bar({ part: "toolbar", keywords: FILTER_KEYWORDS, ownership: "all" });
    expect(screen.getByTestId(DB_SEARCH)).toBeInTheDocument();
    expect(screen.getByTestId(DB_SORT)).toBeInTheDocument();
    expect(screen.getByTestId(DB_RESULT_COUNT)).toBeInTheDocument();
    expect(screen.getByTestId(DB_FILTER_CLEAR)).toBeInTheDocument();
    expect(screen.queryByTestId(filterCostId("2"))).toBeNull();
    expect(screen.queryByTestId(filterKeywordId("Taunt"))).toBeNull();
    expect(screen.queryByTestId(filterOwnershipId("owned"))).toBeNull();
    expect(screen.queryByTestId("db-filter-toggle")).toBeNull();
    cleanup();
    bar({ part: "chips", keywords: FILTER_KEYWORDS, ownership: "all" });
    expect(screen.queryByTestId(DB_FILTERS)).toBeNull();
    const chips = screen.getByRole("group", { name: "Filters" });
    expect(chips).toHaveClass("db-filters--chips");
    expect(chips).toHaveAttribute("data-expanded", "true");
    expect(screen.queryByTestId(DB_SEARCH)).toBeNull();
    expect(screen.queryByTestId(DB_SORT)).toBeNull();
    expect(screen.queryByTestId("db-filter-toggle")).toBeNull();
    for (const id of [filterCostId("2"), filterSetId("Core"), filterTypeId("Unit"), filterRarityId("Rare"), filterKeywordId("Taunt"), filterOwnershipId("owned")]) {
      expect(screen.getByTestId(id), id).toBeInTheDocument();
    }
  });

  it("R3734000 the Set and Newest sorts are offered, and a bar given its own sorts offers those alone", () => {
    bar();
    const options = within(screen.getByTestId(DB_SORT)).getAllByRole("option").map((option) => option.textContent);
    expect(options).toContain("Set");
    expect(options).toContain("Newest");
    expect(options).toContain("Win rate");
    cleanup();
    bar({ sorts: ["cost", "newest"] });
    expect(within(screen.getByTestId(DB_SORT)).getAllByRole("option").map((option) => option.textContent)).toEqual(["Cost", "Newest"]);
  });

  it("R711000 the card list's count groups its digits: 1040 reads 1,040 cards, 1 reads 1 card, 999 reads 999 cards", () => {
    for (const [count, text] of [
      [1040, "1,040 cards"],
      [1, "1 card"],
      [999, "999 cards"],
    ] as const) {
      bar({ count });
      expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveTextContent(text);
      expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(count));
      cleanup();
    }
  });

  it("R711000 the card list's count reads 1,040张牌 in Chinese", async () => {
    await act(async () => {
      await setLocale("zh-CN");
    });
    bar({ count: 1040 });
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveTextContent("1,040张牌");
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", "1040");
  });
});

// #7190: the deck editor's pool is virtual (#2334). The whole catalog behind it mounts only
// the rows near the view, while adding a card, opening its detail and filtering work as before.
describe("the virtual editor pool (#7190)", () => {
  const SHAPE: PoolShape = { columns: 4, rowHeight: 100, rowGap: 10, paddingTop: 10 };
  const TOP: PoolBand = { top: 0, bottom: 300 };

  /** The real catalog, every card owned: the ~700-id pool a big collection opens. */
  const BIG_CATALOG: CatalogSnapshot = { version: "7190", cards: CORE_CATALOG };
  const BIG_COLLECTION: Collection = Object.fromEntries(Object.keys(CORE_CATALOG).map((id) => [id, 1]));

  /** The pool the editor shows for it, as DeckEditor computes it. */
  function bigPool(): readonly string[] {
    return visiblePool(BIG_CATALOG, BIG_COLLECTION, DEFAULT_FILTER, DEFAULT_SORT);
  }

  function mountedIds(): string[] {
    const pool = screen.getByTestId(CARD_POOL);
    return Array.from(pool.querySelectorAll<HTMLElement>(".db-item")).map((item) => item.getAttribute("data-card") ?? "");
  }

  /** Moves the mocked view, as the browser's scroll does. */
  function scrollPool(band: PoolBand): void {
    editorLayout.band = band;
    act(() => {
      fireEvent.scroll(screen.getByTestId(CARD_POOL));
    });
  }

  afterEach(() => {
    editorLayout.shape = null;
    editorLayout.band = TOP;
  });

  it("#7190 a 700-id editor pool mounts only windowed rows plus overscan, under tracks for every row", () => {
    editorLayout.shape = SHAPE;
    editorLayout.band = TOP;
    mount([], { catalog: BIG_CATALOG, collection: BIG_COLLECTION });
    const pool = bigPool();
    expect(pool.length).toBeGreaterThan(500);

    const reach = poolWindow(pool.length, SHAPE, TOP);
    const rows = pool.slice(reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns);
    expect(mountedIds()).toEqual(rows);
    expect(rows.length).toBeLessThan(pool.length);
    expect(screen.queryByTestId(poolCardId(pool[pool.length - 1] ?? ""))).toBeNull();

    expect(screen.getByTestId(CARD_POOL)).toHaveClass("db-pool--virtual");
    expect(screen.getByTestId(CARD_POOL).style.gridTemplateRows).toBe(
      `repeat(${String(Math.ceil(pool.length / SHAPE.columns))}, 100px)`,
    );
  });

  it("#7190 a card scrolled into the mocked band adds to the open deck with the status toast", () => {
    editorLayout.shape = SHAPE;
    editorLayout.band = TOP;
    mount([], { catalog: BIG_CATALOG, collection: BIG_COLLECTION });
    const pool = bigPool();
    const target = pool[150] ?? "";
    expect(screen.queryByTestId(poolCardId(target))).toBeNull();

    const row = Math.floor(150 / SHAPE.columns);
    const middle = row * (SHAPE.rowHeight + SHAPE.rowGap) + SHAPE.rowHeight / 2;
    scrollPool({ top: middle - 150, bottom: middle + 150 });
    expect(mountedIds()).toContain(target);

    fireEvent.click(screen.getByTestId(addPoolId(target)));
    expect(screen.getByTestId(deckCardId(target))).toBeInTheDocument();
    const name = BIG_CATALOG.cards[target]?.name;
    expect(name).toBeDefined();
    expect(screen.getByTestId(DECK_STATUS)).toHaveTextContent(name ?? "");
  });

  it("#7190 a click on a mounted card opens its detail, whose add puts it into the open deck", () => {
    editorLayout.shape = SHAPE;
    editorLayout.band = TOP;
    mount([], { catalog: BIG_CATALOG, collection: BIG_COLLECTION });
    const target = bigPool()[0] ?? "";
    fireEvent.click(screen.getByTestId(poolCardId(target)));
    const name = BIG_CATALOG.cards[target]?.name;
    expect(name).toBeDefined();
    expect(detailName()).toBe(name);
    const add = screen.getByTestId(DB_DETAIL_ADD);
    expect(add).toBeEnabled();
    fireEvent.click(add);
    expect(screen.getByTestId(deckCardId(target))).toBeInTheDocument();
  });

  it("#7190 filtering a 700-id virtual pool narrows the mounted rows to the matches", () => {
    editorLayout.shape = SHAPE;
    editorLayout.band = TOP;
    mount([], { catalog: BIG_CATALOG, collection: BIG_COLLECTION });
    const total = bigPool().length;
    search("Zephrys");
    const matches = visiblePool(BIG_CATALOG, BIG_COLLECTION, { ...DEFAULT_FILTER, search: "Zephrys" }, DEFAULT_SORT);
    expect(matches.length).toBeGreaterThan(0);
    expect(matches.length).toBeLessThan(total);
    expect(screen.getByTestId(DB_RESULT_COUNT)).toHaveAttribute("data-count", String(matches.length));

    const reach = poolWindow(matches.length, SHAPE, TOP);
    expect(mountedIds()).toEqual(matches.slice(reach.firstRow * SHAPE.columns, (reach.lastRow + 1) * SHAPE.columns));

    const target = matches[0] ?? "";
    fireEvent.click(screen.getByTestId(poolCardId(target)));
    expect(detailName()).toBe(BIG_CATALOG.cards[target]?.name);
  });
});
