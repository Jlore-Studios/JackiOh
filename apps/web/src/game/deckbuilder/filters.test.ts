// Polish 6, slice D: the deck builder's filter and sort semantics, pure (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md,
// B31–B36; the DOM half is browse.test.tsx). The inline catalog has every cost shape the Surface
// names and all five types.

import type { CardCost, CardDef, CardFace, CardType, Rarity, SetName, Tag } from "@jackioh/shared";
import type { CatalogSnapshot, Collection } from "@jackioh/validator";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG as CORE_CATALOG } from "@jackioh/cards";
import { SHIPPED_SETS, setShips } from "@jackioh/shared";
import { CHINESE, CHINESE_TERMS, loadCardTables, readerName, resetCardTablesForTests } from "../../cards/chinese.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import { GLITCH_DEF_ID, RULE_MADE_DEF_IDS } from "@jackioh/engine/config";

import {
  ALMANAC_CHIP_TAGS,
  ALMANAC_SETS,
  ALMANAC_SHIPPED_CHIP_TAGS,
  ALMANAC_TAGS,
  ASSAULT_TAGS,
  COST_BUCKETS,
  CURVE_TOP,
  DECK_CHIP_TAGS,
  DEFAULT_FILTER,
  DEFAULT_SORT,
  FILTER_KEYWORDS,
  FILTER_RARITIES,
  FILTER_SETS,
  FILTER_TAGS,
  FILTER_TYPES,
  OWNERSHIPS,
  SORT_KEYS,
  almanacPool,
  almanacSets,
  collectionPool,
  costBucket,
  costOrder,
  deckListOrder,
  keepOffered,
  manaCurve,
  matchesFilter,
  printedPrice,
  searchMatches,
  shippedTags,
  sortPool,
  tileCost,
  visiblePool,
  type CostBucket,
  type PoolFilter,
  type PoolSort,
  type SortKey,
} from "./filters.ts";
import { PATCH_LOG } from "../../patches/ribbon.ts";
import { poolFrom } from "./loadout.ts";
import { almanacShows } from "./shelf.ts";
import {
  filterCostId,
  filterKeywordId,
  filterOwnershipId,
  filterRarityId,
  filterSetId,
  filterTagId,
  filterTypeId,
  slugOf,
} from "./testids.ts";

// The inline catalog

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
  // Its radiant stats are the biggest in the set, so a sort that read the radiant face instead of
  // the base one would move it.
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
  // Nobody owns this one (see COLLECTION).
  def({ id: "x-09", index: "9", name: "Iron Sentry", type: "Unit", tags: ["Human"], rarity: "Common", cost: 2,
    base: { attack: 0, health: 8, keywords: [{ kind: "Armor", n: 2 }], text: "Armor 2" },
    radiant: { attack: 0, health: 16, keywords: [{ kind: "Armor", n: 4 }], text: "Armor 4" } }),
  // The twins tie on cost and (case-insensitively) on name, so the numeric index decides: 12
  // before 100, which a string comparison would get backwards. Each carries a
  // keyword its text never mentions: Divine Shield on the radiant face, Poisonous on the base one.
  def({ id: "x-10", index: "100", name: "Mirror Twin", type: "Unit", rarity: "Common", cost: 4,
    base: { attack: 4, health: 4, text: "Reflects light" },
    radiant: { attack: 8, health: 8, keywords: [{ kind: "Divine Shield" }], text: "Reflects more light" } }),
  def({ id: "x-11", index: "12", name: "mirror twin", type: "Unit", rarity: "Common", cost: 4,
    base: { attack: 4, health: 4, keywords: [{ kind: "Poisonous" }], text: "Reflects light" },
    radiant: { attack: 8, health: 8, text: "Reflects more light" } }),
  def({ id: "x-t1", index: "T-1", name: "Sprout Token", type: "Unit", tags: ["Token"], rarity: "Token", token: true, cost: 1,
    base: { attack: 1, health: 1 }, radiant: { attack: 2, health: 2 } }),
];

const CATALOG: CatalogSnapshot = {
  version: "polish-6-filters",
  cards: Object.fromEntries(DEFS.map((d) => [d.id, d])),
};

/** Everything but x-09. The token is owned too, to prove it is left out as a token. */
const COLLECTION: Collection = Object.fromEntries(DEFS.filter((d) => d.id !== "x-09").map((d) => [d.id, 1]));

const ALL_IDS: readonly string[] = DEFS.filter((d) => !d.token).map((d) => d.id);
const UNOWNED = "x-09";
const TOKEN = "x-t1";

function card(id: string): CardDef {
  const found = CATALOG.cards[id];
  if (found === undefined) throw new Error(`inline catalog has no ${id}`);
  return found;
}

function filter(over: Partial<PoolFilter> = {}): PoolFilter {
  return { ...DEFAULT_FILTER, ...over };
}

function owned(ids: readonly string[]): string[] {
  return ids.filter((id) => id !== UNOWNED);
}

/**
 * Every non-token card under each sort, worked out by hand from the rules the Surface states:
 * the primary key flips with `dir`; ties break ascending by cost, then name (case-insensitive),
 * then numeric index; for attack and health the three cards with no stats go last either way.
 */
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
  // Every card here is Core and no patch added one (issue #3734), so both keys tie and the ties' order, cost then name then
  // index, is the whole order, whichever way `dir` points. The real catalog's own set and patch orders are
  // proved below.
  set: {
    asc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
    desc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
  },
  newest: {
    asc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
    desc: ["x-01", "x-02", "x-06", "x-09", "x-07", "x-08", "x-11", "x-10", "x-03", "x-04", "x-05"],
  },
};

describe("the filter vocabulary (B31, B34)", () => {
  it("B31 COST_BUCKETS runs 0 to 5, then 6+, then X, and CURVE_TOP is 6", () => {
    expect([...COST_BUCKETS]).toEqual(["0", "1", "2", "3", "4", "5", "6+", "X"]);
    expect(CURVE_TOP).toBe(6);
  });

  it("B31 the type, tag and rarity chips cover the deckable vocabulary and never Token", () => {
    expect([...FILTER_TYPES]).toEqual(["Unit", "Spell", "Field Spell", "Trap", "Field Trap"]);
    expect([...FILTER_TAGS]).toEqual([
      "Human",
      "Felinor",
      "KY",
      "CN",
      "Fruit",
      "Call to Chaos",
      "Quickdraw",
      "Jlockeed",
      "Book",
      "Pancake",
      "Plague",
      "Catalyst",
      "Acclaimed",
      "Wincon",
      "Potion",
      "Terminus",
      "Quest",
      "Otherworldly",
      "Jelly Bean",
      "Drone Core",
      "Weapon",
      "Legacy",
      "Resource",
      "Mindustrial",
      "Mineral",
      "Plagiarized",
      "Roblox-Tool",
      "Losecon",
      "Miner",
      "Item",
      "Defense-Item",
      "Power-Item",
      "Crystal-Item",
      "Utility-Item",
      "Consumable-Item",
      "Heroic",
      "Disciple",
      "Trace",
      "Beast",
      "Fleet",
    ]);
    // Only the ten AI tokens carry "AI", the Prime tokens "Prime" and Otherworldly Removal's three
    // tokens "Other-Origins" (R1837000), and the pool never offers a Token. "Resource" is offered
    // since Spice, a card a deck may hold, carries it (R5524000).
    expect(FILTER_TAGS).not.toContain("AI");
    expect(FILTER_TAGS).not.toContain("Prime");
    expect(FILTER_TAGS).not.toContain("Other-Origins");
    expect(FILTER_TAGS).toContain("Resource");
    expect([...FILTER_RARITIES]).toEqual(["Common", "Rare", "Epic", "Legendary", "Mythic"]);
    expect(FILTER_TAGS).not.toContain("Token");
    expect(FILTER_RARITIES).not.toContain("Token");
  });

  it("B31 DEFAULT_FILTER constrains nothing but ownership", () => {
    expect(DEFAULT_FILTER.sets.size).toBe(0);
    expect(DEFAULT_FILTER.costs.size).toBe(0);
    expect(DEFAULT_FILTER.types.size).toBe(0);
    expect(DEFAULT_FILTER.tags.size).toBe(0);
    expect(DEFAULT_FILTER.keywords.size).toBe(0);
    expect(DEFAULT_FILTER.rarities.size).toBe(0);
    expect(DEFAULT_FILTER.excludedSets.size).toBe(0);
    expect(DEFAULT_FILTER.excludedCosts.size).toBe(0);
    expect(DEFAULT_FILTER.excludedTypes.size).toBe(0);
    expect(DEFAULT_FILTER.excludedTags.size).toBe(0);
    expect(DEFAULT_FILTER.excludedKeywords.size).toBe(0);
    expect(DEFAULT_FILTER.excludedRarities.size).toBe(0);
    expect(DEFAULT_FILTER.search).toBe("");
    expect(DEFAULT_FILTER.ownedOnly).toBe(true);
  });

  it("B34 there are nine sort keys, and the default sort is cost ascending", () => {
    expect([...SORT_KEYS].sort()).toEqual(["attack", "cost", "health", "name", "newest", "rarity", "set", "type", "winRate"]);
    expect(SORT_KEYS).toHaveLength(9);
    expect(DEFAULT_SORT).toEqual({ key: "cost", dir: "asc" });
  });

  it("B31 chip testids slug their value, and the cost chips keep 6+ and X as they are", () => {
    expect(slugOf("Call to Chaos")).toBe("call-to-chaos");
    expect(slugOf("Field Trap")).toBe("field-trap");
    expect(slugOf("KY")).toBe("ky");
    expect(slugOf("Field Spell")).toBe("field-spell");
    expect(filterCostId("6+")).toBe("db-filter-cost-6+");
    expect(filterCostId("X")).toBe("db-filter-cost-X");
    expect(filterCostId("0")).toBe("db-filter-cost-0");
    expect(filterTypeId("Field Spell")).toBe("db-filter-type-field-spell");
    expect(filterTagId("Call to Chaos")).toBe("db-filter-tag-call-to-chaos");
    expect(filterRarityId("Legendary")).toBe("db-filter-rarity-legendary");
    expect(filterKeywordId("Divine Shield")).toBe("db-filter-keyword-divine-shield");
    expect(filterOwnershipId("missing")).toBe("db-filter-ownership-missing");
  });
});

describe("costBucket and costOrder (B31)", () => {
  const BUCKETS: [CardCost, CostBucket][] = [
    [0, "0"],
    [1, "1"],
    [5, "5"],
    [6, "6+"],
    [7, "6+"],
    [100, "6+"],
    ["X", "X"],
    [{ base: 2, embiggen: 4 }, "2"],
    [{ base: 5, embiggen: 7 }, "5"],
    [{ base: 6, embiggen: 8 }, "6+"],
  ];

  for (const [cost, bucket] of BUCKETS) {
    it(`B31 costBucket(${JSON.stringify(cost)}) is "${bucket}"`, () => {
      expect(costBucket(cost)).toBe(bucket);
    });
  }

  it("B31 an embiggen card is never filed under its embiggen price", () => {
    expect(costBucket({ base: 2, embiggen: 4 })).not.toBe("4");
    expect(costBucket({ base: 3, embiggen: 5 })).not.toBe("5");
  });

  it("#2160 printedPrice is the number, the embiggen base or X, and tileCost prints it, blank without a cost", () => {
    expect(printedPrice(0)).toBe(0);
    expect(printedPrice(7)).toBe(7);
    expect(printedPrice({ base: 2, embiggen: 4 })).toBe(2);
    expect(printedPrice("X")).toBe("X");
    expect(tileCost(10)).toBe("10");
    expect(tileCost({ base: 3, embiggen: 5 })).toBe("3");
    expect(tileCost("X")).toBe("X");
    expect(tileCost(undefined)).toBe("");
  });

  it("B31 costOrder is the number, the embiggen base, and +Infinity for X", () => {
    expect(costOrder(0)).toBe(0);
    expect(costOrder(3)).toBe(3);
    expect(costOrder(100)).toBe(100);
    expect(costOrder({ base: 2, embiggen: 4 })).toBe(2);
    expect(costOrder("X")).toBe(Number.POSITIVE_INFINITY);
  });
});

describe("tileCost (#2644)", () => {
  it("prints a number, X, an embiggen card's base price, and nothing for no cost", () => {
    expect(tileCost(3)).toBe("3");
    expect(tileCost(10)).toBe("10");
    expect(tileCost("X")).toBe("X");
    expect(tileCost({ base: 4, embiggen: 2 })).toBe("4");
    expect(tileCost(undefined)).toBe("");
  });
});

function matching(f: PoolFilter): string[] {
  return ALL_IDS.filter((id) => matchesFilter(card(id), f));
}

describe("matchesFilter (B31)", () => {
  it("B31 the default filter matches every card", () => {
    expect(matching(DEFAULT_FILTER)).toEqual(ALL_IDS);
  });

  it("B31 ownership is not matchesFilter's job: an unowned card still matches with ownedOnly on", () => {
    expect(matchesFilter(card(UNOWNED), filter({ ownedOnly: true }))).toBe(true);
  });

  it("B31 cost 6+ holds 6 and 100", () => {
    expect(matching(filter({ costs: new Set<CostBucket>(["6+"]) }))).toEqual(["x-03", "x-04"]);
  });

  it("B31 cost X holds only the X card", () => {
    expect(matching(filter({ costs: new Set<CostBucket>(["X"]) }))).toEqual(["x-05"]);
  });

  it("B31 an embiggen card is found under its base price and not its embiggen price", () => {
    expect(matching(filter({ costs: new Set<CostBucket>(["2"]) }))).toEqual(["x-06", "x-09"]);
    expect(matching(filter({ costs: new Set<CostBucket>(["4"]) }))).toEqual(["x-10", "x-11"]);
    expect(matching(filter({ costs: new Set<CostBucket>(["5"]) }))).toEqual([]);
  });

  it("B31 chips in one group OR together", () => {
    expect(matching(filter({ costs: new Set<CostBucket>(["0", "1"]) }))).toEqual(["x-01", "x-02"]);
    expect(matching(filter({ tags: new Set<Tag>(["Felinor", "Fruit"]) }))).toEqual(["x-02", "x-05"]);
  });

  it("B31 groups AND together", () => {
    expect(matching(filter({ costs: new Set<CostBucket>(["3"]), types: new Set<CardType>(["Unit"]) }))).toEqual(["x-08"]);
    expect(matching(filter({ tags: new Set<Tag>(["Human"]), rarities: new Set<Rarity>(["Rare"]) }))).toEqual(["x-07"]);
  });

  it("B31 groups that share no card give nothing", () => {
    expect(matching(filter({ types: new Set<CardType>(["Spell"]), rarities: new Set<Rarity>(["Mythic"]) }))).toEqual([]);
  });

  it("B31 a Trap chip does not take Field Traps, nor a Spell chip Field Spells", () => {
    expect(matching(filter({ types: new Set<CardType>(["Trap"]) }))).toEqual(["x-06"]);
    expect(matching(filter({ types: new Set<CardType>(["Spell"]) }))).toEqual(["x-03"]);
    expect(matching(filter({ types: new Set<CardType>(["Field Trap"]) }))).toEqual(["x-07"]);
  });

  it("B31 a tag chip matches any card carrying that tag among others", () => {
    expect(matching(filter({ tags: new Set<Tag>(["Human"]) }))).toEqual(["x-01", "x-07", "x-09"]);
    expect(matching(filter({ tags: new Set<Tag>(["CN"]) }))).toEqual(["x-07"]);
  });

  it("B31 an untagged card never passes a tag chip", () => {
    expect(card("x-04").tags).toEqual([]);
    for (const tag of FILTER_TAGS) {
      expect(matchesFilter(card("x-04"), filter({ tags: new Set<Tag>([tag]) })), tag).toBe(false);
    }
  });

  it("B31 a rarity chip matches that rarity only", () => {
    expect(matching(filter({ rarities: new Set<Rarity>(["Mythic"]) }))).toEqual(["x-04"]);
    expect(matching(filter({ rarities: new Set<Rarity>(["Legendary", "Epic"]) }))).toEqual(["x-03", "x-05", "x-08"]);
  });

  it("R5528000 an excluded chip hides its cards in every group", () => {
    // Every inline card is Core, so excluding Core empties the pool while excluding Classic keeps it whole.
    expect(matching(filter({ excludedSets: new Set<SetName>(["Core"]) }))).toEqual([]);
    expect(matching(filter({ excludedSets: new Set<SetName>(["Classic"]) }))).toEqual(ALL_IDS);
    expect(matching(filter({ excludedCosts: new Set<CostBucket>(["0"]) }))).toEqual(ALL_IDS.filter((id) => id !== "x-01"));
    expect(matching(filter({ excludedTypes: new Set<CardType>(["Unit"]) }))).toEqual(["x-03", "x-05", "x-06", "x-07"]);
    expect(matching(filter({ excludedTags: new Set<Tag>(["Human"]) }))).toEqual(
      ALL_IDS.filter((id) => !["x-01", "x-07", "x-09"].includes(id)),
    );
    expect(matching(filter({ excludedKeywords: new Set(["Taunt"]) }))).toEqual(ALL_IDS.filter((id) => id !== "x-02"));
    expect(matching(filter({ excludedRarities: new Set<Rarity>(["Rare"]) }))).toEqual(
      ALL_IDS.filter((id) => !["x-02", "x-07"].includes(id)),
    );
  });

  it("R5528000 one excluded tag hides a card that carries it among others", () => {
    expect(matching(filter({ excludedTags: new Set<Tag>(["Human"]) }))).not.toContain("x-07");
    expect(matching(filter({ excludedTags: new Set<Tag>(["CN"]) }))).not.toContain("x-07");
    expect(matching(filter({ excludedTags: new Set<Tag>(["CN"]) }))).toContain("x-01");
  });

  it("R5528000 include and exclude combine within a group", () => {
    expect(matching(filter({ tags: new Set<Tag>(["Human"]), excludedTags: new Set<Tag>(["CN"]) }))).toEqual(["x-01", "x-09"]);
  });

  it("B32 the search is part of the filter", () => {
    expect(matching(filter({ search: "bramble" }))).toEqual(["x-02"]);
    expect(matching(filter({ search: "bramble", costs: new Set<CostBucket>(["0"]) }))).toEqual([]);
  });
});

function found(query: string): string[] {
  return ALL_IDS.filter((id) => searchMatches(card(id), query));
}

describe("searchMatches (B32)", () => {
  it("B32 matches the name, ignoring case", () => {
    expect(found("bramble")).toEqual(["x-02"]);
    expect(found("BRAMBLE")).toEqual(["x-02"]);
    expect(found("aCoRn")).toEqual(["x-01"]);
  });

  it("B32 matches the type", () => {
    expect(found("spell")).toEqual(["x-03", "x-05"]);
  });

  it("B32 matches a tag", () => {
    expect(found("felinor")).toEqual(["x-02"]);
    expect(found("call to chaos")).toEqual(["x-03"]);
  });

  it("B32 matches the rarity", () => {
    expect(found("legendary")).toEqual(["x-05"]);
    expect(found("mythic")).toEqual(["x-04"]);
  });

  it("B32 matches the base text", () => {
    expect(found("exile")).toEqual(["x-04"]);
  });

  it("B32 matches the radiant text", () => {
    expect(found("banana")).toEqual(["x-05"]);
  });

  it("B32 matches a printed keyword kind on either face, even one the text never names", () => {
    expect(found("divine")).toEqual(["x-10"]);
    expect(found("poisonous")).toEqual(["x-11"]);
  });

  it("B32 every whitespace-separated term must occur, in any order and anywhere in the haystack", () => {
    expect(found("field trap")).toEqual(["x-07"]);
    expect(found("rare cat")).toEqual(["x-02"]);
    expect(found("cat rare")).toEqual(["x-02"]);
  });

  it("B32 the query is trimmed and runs of whitespace split it", () => {
    expect(found("   cat \t  rare   ")).toEqual(["x-02"]);
  });

  it("B32 an empty or all-blank query matches everything", () => {
    expect(found("")).toEqual(ALL_IDS);
    expect(found("   ")).toEqual(ALL_IDS);
  });

  it("B32 one term that occurs nowhere rules the card out", () => {
    expect(found("bramble zzz")).toEqual([]);
    expect(found("zzz")).toEqual([]);
  });

  it("B32 the cost and the catalog index are not in the haystack", () => {
    // Deep Void costs 100 and Mirror Twin's index is "100"; neither number is in any text.
    expect(found("100")).toEqual([]);
    expect(found("12")).toEqual([]);
  });

  it("B32 the set name and the card id are not in the haystack", () => {
    expect(found("core")).toEqual([]);
    expect(found("x-01")).toEqual([]);
  });

  it("B32 finds a card with no text by its name, and not by text it does not have", () => {
    expect(found("scout")).toEqual(["x-01"]);
    expect(found("scout damage")).toEqual([]);
  });
});

describe("sortPool (B34)", () => {
  for (const key of ["cost", "name", "rarity", "attack", "health", "type"] as const) {
    for (const dir of ["asc", "desc"] as const) {
      it(`B34 sorts by ${key} ${dir}`, () => {
        const sort: PoolSort = { key, dir };
        // Fed in reverse catalog order, so an identity sort cannot pass.
        expect(sortPool([...ALL_IDS].reverse(), CATALOG, sort)).toEqual(SORTED[key][dir]);
      });
    }
  }

  it("B34 ties break by cost, then name, then numeric index, ascending even when the key is descending", () => {
    const desc = sortPool(ALL_IDS, CATALOG, { key: "cost", dir: "desc" });
    expect(desc.indexOf("x-07")).toBeLessThan(desc.indexOf("x-08"));
    expect(desc.indexOf("x-11")).toBeLessThan(desc.indexOf("x-10"));
  });

  it("B34 cards without stats go last for attack and health, in both directions", () => {
    const statless = ["x-03", "x-05", "x-06", "x-07"];
    for (const key of ["attack", "health"] as const) {
      for (const dir of ["asc", "desc"] as const) {
        const tail = sortPool(ALL_IDS, CATALOG, { key, dir }).slice(-statless.length);
        expect([...tail].sort(), `${key} ${dir}`).toEqual(statless);
      }
    }
  });

  it("B34 attack and health read the base face, not the radiant one", () => {
    // x-01 is 1/1 on its base face and 20/20 radiant.
    expect(sortPool(["x-04", "x-01"], CATALOG, { key: "attack", dir: "asc" })).toEqual(["x-01", "x-04"]);
    expect(sortPool(["x-04", "x-01"], CATALOG, { key: "health", dir: "asc" })).toEqual(["x-01", "x-04"]);
  });

  it("B34 an empty list sorts to an empty list", () => {
    expect(sortPool([], CATALOG, DEFAULT_SORT)).toEqual([]);
  });

  it("B34 sortPool leaves the list it was given untouched", () => {
    const ids = [...ALL_IDS].reverse();
    const copy = [...ids];
    sortPool(ids, CATALOG, { key: "name", dir: "asc" });
    expect(ids).toEqual(copy);
  });

  it("R654 sorts by winRate: cards above sample threshold first, unsampled cards last", () => {
    const winRates = new Map([
      ["x-01", { winRate: 0.55, hasEnoughGames: true }],
      ["x-02", { winRate: 0.65, hasEnoughGames: true }],
      ["x-03", { winRate: 0.4, hasEnoughGames: true }],
      ["x-04", { winRate: 0.99, hasEnoughGames: false }],
      ["x-05", { winRate: null, hasEnoughGames: false }],
    ]);
    const ids = ["x-01", "x-02", "x-03", "x-04", "x-05"];

    const desc = sortPool(ids, CATALOG, { key: "winRate", dir: "desc" }, winRates);
    expect(desc.slice(0, 3)).toEqual(["x-02", "x-01", "x-03"]);
    expect(desc.slice(3)).toEqual(["x-04", "x-05"]);

    const asc = sortPool(ids, CATALOG, { key: "winRate", dir: "asc" }, winRates);
    expect(asc.slice(0, 3)).toEqual(["x-03", "x-01", "x-02"]);
    expect(asc.slice(3)).toEqual(["x-04", "x-05"]);
  });
});

describe("visiblePool (B31, B33, B34)", () => {
  it("B33 by default it shows the owned non-token cards, cost ascending", () => {
    expect(visiblePool(CATALOG, COLLECTION, DEFAULT_FILTER, DEFAULT_SORT)).toEqual(owned(SORTED.cost.asc));
  });

  it("B33 never offers a token, even an owned one", () => {
    expect(visiblePool(CATALOG, COLLECTION, DEFAULT_FILTER, DEFAULT_SORT)).not.toContain(TOKEN);
    expect(visiblePool(CATALOG, COLLECTION, filter({ ownedOnly: false }), DEFAULT_SORT)).not.toContain(TOKEN);
    expect(visiblePool(CATALOG, null, filter({ ownedOnly: false }), DEFAULT_SORT)).not.toContain(TOKEN);
  });

  it("B33 with ownedOnly off it shows every non-token card", () => {
    expect(visiblePool(CATALOG, COLLECTION, filter({ ownedOnly: false }), DEFAULT_SORT)).toEqual(SORTED.cost.asc);
  });

  it("B33 with no collection it shows every non-token card, whatever ownedOnly says", () => {
    expect(visiblePool(CATALOG, null, DEFAULT_FILTER, DEFAULT_SORT)).toEqual(SORTED.cost.asc);
  });

  it("B33 an id only the collection knows never reaches the pool", () => {
    const collection: Collection = { ...COLLECTION, "ghost-001": 1 };
    expect(visiblePool(CATALOG, collection, DEFAULT_FILTER, DEFAULT_SORT)).not.toContain("ghost-001");
  });

  it("B31 filters, then sorts by the sort it is given", () => {
    const f = filter({ costs: new Set<CostBucket>(["3", "4"]) });
    expect(visiblePool(CATALOG, COLLECTION, f, { key: "name", dir: "desc" })).toEqual(["x-11", "x-10", "x-08", "x-07"]);
  });

  it("B31 an owned-only search for an unowned card finds nothing", () => {
    expect(visiblePool(CATALOG, COLLECTION, filter({ search: "iron" }), DEFAULT_SORT)).toEqual([]);
    expect(visiblePool(CATALOG, COLLECTION, filter({ search: "iron", ownedOnly: false }), DEFAULT_SORT)).toEqual([UNOWNED]);
  });

  it("B31 a filter nothing passes gives an empty pool", () => {
    expect(visiblePool(CATALOG, COLLECTION, filter({ costs: new Set<CostBucket>(["5"]) }), DEFAULT_SORT)).toEqual([]);
  });
});

describe("manaCurve (B36)", () => {
  it("B36 counts a deck's cards per bucket, embiggen under the base price", () => {
    const deck = ["x-05", "x-08", "x-01", "x-07", "x-02", "x-04", "x-06"];
    expect(manaCurve(deck, CATALOG)).toEqual({ "0": 1, "1": 1, "2": 1, "3": 2, "4": 0, "5": 0, "6+": 1, X: 1 });
  });

  it("B36 an empty deck has every bucket at zero", () => {
    expect(manaCurve([], CATALOG)).toEqual({ "0": 0, "1": 0, "2": 0, "3": 0, "4": 0, "5": 0, "6+": 0, X: 0 });
  });

  it("B36 skips ids the catalog does not know", () => {
    expect(manaCurve(["x-03", "core-999", "x-04"], CATALOG)).toEqual({
      "0": 0, "1": 0, "2": 0, "3": 0, "4": 0, "5": 0, "6+": 2, X: 0,
    });
  });

  it("B36 has exactly the eight COST_BUCKETS keys", () => {
    expect(Object.keys(manaCurve(["x-01"], CATALOG)).sort()).toEqual([...COST_BUCKETS].sort());
  });
});

describe("deckListOrder (B35)", () => {
  it("B35 orders tiles by cost, then name, with unknown ids last", () => {
    const draft = ["x-05", "core-999", "x-01", "x-08", "x-07", "x-04", "x-06"];
    expect(deckListOrder(draft, CATALOG)).toEqual(["x-01", "x-06", "x-07", "x-08", "x-04", "x-05", "core-999"]);
  });

  it("B35 breaks a tie on cost and name by id", () => {
    const twins: CatalogSnapshot = {
      version: "polish-6-twins",
      cards: {
        "y-2": def({ id: "y-2", index: "2", name: "Same Card", type: "Unit", rarity: "Common", cost: 1 }),
        "y-1": def({ id: "y-1", index: "1", name: "Same Card", type: "Unit", rarity: "Common", cost: 1 }),
      },
    };
    expect(deckListOrder(["y-2", "y-1"], twins)).toEqual(["y-1", "y-2"]);
  });

  it("B35 leaves the draft it was given in draft order", () => {
    const draft = ["x-05", "x-01", "x-08"];
    const copy = [...draft];
    deckListOrder(draft, CATALOG);
    expect(draft).toEqual(copy);
  });

  it("B35 an empty deck has no tiles", () => {
    expect(deckListOrder([], CATALOG)).toEqual([]);
  });
});

// R711000: the reader's language
describe("R711000 the reader's language", () => {
  afterEach(resetLocaleForTests);
  const REAL: CatalogSnapshot = { version: "r711000-test", cards: CORE_CATALOG };
  function real(id: string): CardDef {
    const found = CORE_CATALOG[id];
    if (found === undefined) throw new Error(`the catalog has no ${id}`);
    return found;
  }
  const CN = (id: string): string => CHINESE[id]?.name ?? "";

  it("R711000 under zh-CN a card's Chinese name finds it in the pool, the almanac and a filter, and its English name still does", async () => {
    expect(searchMatches(real("core-002"), CN("core-002"))).toBe(false);
    await setLocale("zh-CN");
    expect(searchMatches(real("core-002"), CN("core-002"))).toBe(true);
    expect(searchMatches(real("core-002"), "speciesist")).toBe(true);
    expect(matchesFilter(real("core-002"), filter({ search: CN("core-002") }))).toBe(true);
    expect(almanacPool(REAL, filter({ search: CN("core-002") }), DEFAULT_SORT)).toContain("core-002");
    expect(visiblePool(REAL, null, filter({ search: CN("core-002") }), DEFAULT_SORT)).toContain("core-002");
    await setLocale("en");
    expect(searchMatches(real("core-002"), CN("core-002"))).toBe(false);
  });

  it("R711000 under zh-CN the frame's words in Chinese find a card: tag, rarity, type and a keyword its text never names", async () => {
    await setLocale("zh-CN");
    expect(found(CHINESE_TERMS.tags.Felinor)).toEqual(["x-02"]);
    expect(found(CHINESE_TERMS.rarities.Legendary)).toEqual(["x-05"]);
    expect(found(CHINESE_TERMS.types["Field Trap"])).toEqual(["x-07"]);
    expect(found(CHINESE_TERMS.keywords["Divine Shield"])).toEqual(["x-10"]);
    await setLocale("en");
    expect(found(CHINESE_TERMS.tags.Felinor)).toEqual([]);
  });

  it("R711000 under zh-CN each face's Chinese text finds the card", async () => {
    await setLocale("zh-CN");
    // Each face as it prints, its {mana} the card's 1 (#4353).
    const printed = (text: string | undefined): string => (text ?? "∅").replace("{mana}", "1");
    expect(searchMatches(real("core-002"), printed(CHINESE["core-002"]?.base))).toBe(true);
    expect(searchMatches(real("core-002"), printed(CHINESE["core-002"]?.radiant))).toBe(true);
  });

  it("R711000 under zh-CN no catalog card's search reads a raw placeholder", async () => {
    await setLocale("zh-CN");
    for (const def of Object.values(CORE_CATALOG)) expect(searchMatches(def, "{"), def.id).toBe(false);
  });

  it("R711000 the name sort follows the Chinese names under zh-CN, and is today's under English", async () => {
    const ids = ["core-017", "core-006", "core-007"];
    const asc: PoolSort = { key: "name", dir: "asc" };
    const desc: PoolSort = { key: "name", dir: "desc" };
    expect(sortPool(ids, REAL, asc)).toEqual(["core-017", "core-007", "core-006"]);
    await setLocale("zh-CN");
    expect(sortPool(ids, REAL, asc)).toEqual(["core-007", "core-006", "core-017"]);
    expect(sortPool(ids, REAL, desc)).toEqual(["core-017", "core-006", "core-007"]);
    await setLocale("en");
    expect(sortPool(ids, REAL, asc)).toEqual(["core-017", "core-007", "core-006"]);
  });

  it("R711000 the deck list orders a cost's cards by their Chinese names under zh-CN", async () => {
    const draft = ["core-002", "core-011", "core-004", "core-007", "core-008"];
    expect(deckListOrder(draft, REAL)).toEqual(["core-004", "core-007", "core-008", "core-011", "core-002"]);
    await setLocale("zh-CN");
    expect(deckListOrder(draft, REAL)).toEqual(["core-008", "core-007", "core-004", "core-011", "core-002"]);
    await setLocale("en");
    expect(deckListOrder(draft, REAL)).toEqual(["core-004", "core-007", "core-008", "core-011", "core-002"]);
  });
});

// Issue #8947: the collator kept per sort and the search text kept per card.
describe("kept collator and search text (#8947)", () => {
  afterEach(resetLocaleForTests);
  const REAL: CatalogSnapshot = { version: "8947-test", cards: CORE_CATALOG };
  const EVERY_ID = Object.keys(CORE_CATALOG);
  function real(id: string): CardDef {
    const found = CORE_CATALOG[id];
    if (found === undefined) throw new Error(`the catalog has no ${id}`);
    return found;
  }
  const hits = (query: string): string[] => EVERY_ID.filter((id) => searchMatches(real(id), query));

  it("R711000 the full catalog sorts as localeCompare orders it, in English and in Chinese", async () => {
    const order = (left: number, right: number): number => (left < right ? -1 : left > right ? 1 : 0);
    for (const locale of ["en", "zh-CN"] as const) {
      await setLocale(locale);
      const tag = locale === "en" ? undefined : locale;
      const byName = (left: CardDef, right: CardDef): number =>
        readerName(left).localeCompare(readerName(right), tag, { sensitivity: "base" });
      const byCost = (left: CardDef, right: CardDef): number => order(costOrder(left.cost), costOrder(right.cost));
      const byIndex = (left: CardDef, right: CardDef): number => order(Number.parseFloat(left.index), Number.parseFloat(right.index));
      const expected = {
        cost: (left: CardDef, right: CardDef): number => byCost(left, right) || byName(left, right) || byIndex(left, right),
        name: (left: CardDef, right: CardDef): number => byName(left, right) || byCost(left, right) || byIndex(left, right),
      };
      for (const key of ["cost", "name"] as const) {
        expect(sortPool(EVERY_ID, REAL, { key, dir: "asc" }), `${locale} ${key}`).toEqual(
          [...EVERY_ID].sort((left, right) => expected[key](real(left), real(right))),
        );
      }
    }
  });

  it("#8947 a full sort builds one collator and a second sort builds none", () => {
    const RealCollator = Intl.Collator;
    let built = 0;
    class CountingCollator extends RealCollator {
      constructor(locales?: Intl.LocalesArgument, options?: Intl.CollatorOptions) {
        super(locales as string | string[] | undefined, options);
        built++;
      }
    }
    const compared = vi.spyOn(String.prototype, "localeCompare");
    Object.defineProperty(Intl, "Collator", { value: CountingCollator, configurable: true, writable: true });
    try {
      sortPool(EVERY_ID, REAL, { key: "name", dir: "asc" });
      expect(built).toBe(1);
      sortPool(EVERY_ID, REAL, DEFAULT_SORT);
      deckListOrder(EVERY_ID, REAL);
      expect(built).toBe(1);
      expect(compared).not.toHaveBeenCalled();
    } finally {
      Object.defineProperty(Intl, "Collator", { value: RealCollator, configurable: true, writable: true });
      compared.mockRestore();
    }
  });

  it("#8947 a card's search text is built once until the reader's language changes", async () => {
    let reads = 0;
    const counted = def({ id: "x-99", index: "99", name: "Counted Card", type: "Spell", rarity: "Common", cost: 1 });
    Object.defineProperty(counted.base, "text", {
      get: () => {
        reads++;
        return "Draw a card";
      },
    });
    const search = (): void => {
      expect(searchMatches(counted, "draw")).toBe(true);
      expect(searchMatches(counted, "counted")).toBe(true);
      expect(matchesFilter(counted, filter({ search: "card" }))).toBe(true);
    };
    search();
    expect(reads).toBe(1);
    await setLocale("zh-CN");
    search();
    const inChinese = reads;
    expect(inChinese).toBeGreaterThan(1);
    search();
    expect(reads).toBe(inChinese);
    await setLocale("en");
    search();
    expect(reads).toBe(inChinese + 1);
  });

  it("R711000 a search finds the same cards after a switch to Chinese and back", async () => {
    const chinese = CHINESE["core-002"]?.name ?? "";
    const queries = [chinese, "speciesist", CHINESE_TERMS.tags.Felinor];
    const before = queries.map(hits);
    expect(before[0]).toEqual([]);
    expect(before[1]).toContain("core-002");
    await setLocale("zh-CN");
    const during = queries.map(hits);
    expect(during[0]).toContain("core-002");
    expect(during[1]).toContain("core-002");
    expect(during[2]?.length).toBeGreaterThan(0);
    await setLocale("en");
    expect(queries.map(hits)).toEqual(before);
  });

  it("R711000 a search made before the Chinese tables arrive finds Chinese words once they do", async () => {
    await setLocale("zh-CN");
    const chinese = CHINESE["core-002"]?.name ?? "";
    expect(chinese).not.toBe("");
    try {
      resetCardTablesForTests();
      expect(searchMatches(real("core-002"), chinese)).toBe(false);
      await loadCardTables();
      expect(searchMatches(real("core-002"), chinese)).toBe(true);
    } finally {
      // Later tests in this file read the tables.
      await loadCardTables();
    }
  });
});

// R278: the Jlockeed tag
describe("the set chips (R380: one format, every set)", () => {
  const REAL: CatalogSnapshot = { version: "v0.2.0-test", cards: CORE_CATALOG };
  const setOf = (id: string): string | undefined => CORE_CATALOG[id]?.set;

  it("offers one chip per shipped set, Classic+ with a testid of its own", () => {
    expect([...FILTER_SETS]).toEqual(["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++", "Vainglorious", "Vainglorious+"]);
    expect(FILTER_SETS.map(filterSetId)).toEqual([
      "db-filter-set-core",
      "db-filter-set-classic",
      "db-filter-set-classic-plus",
      "db-filter-set-meditative",
      "db-filter-set-meditative-plus",
      "db-filter-set-stinkyscape",
      "db-filter-set-training-grounds",
      "db-filter-set-stinkyscape-plus",
      "db-filter-set-felinors-vs-humans",
      "db-filter-set-stinkyscape-plus-plus",
      "db-filter-set-vainglorious",
      "db-filter-set-vainglorious-plus",
    ]);
  });

  it("a set chip keeps that set's cards and nothing else, and two chips keep both sets", () => {
    const pool = (sets: readonly SetName[]): readonly string[] =>
      visiblePool(REAL, null, { ...DEFAULT_FILTER, ownedOnly: false, sets: new Set<SetName>(sets) }, DEFAULT_SORT);
    // R5497000: a card only a rule makes (the Dormant Starship, of Stinkyscape) is no more deckable than a Token.
    const deckableIn = (sets: readonly SetName[]): number =>
      Object.values(CORE_CATALOG).filter((def) => !def.token && !RULE_MADE_DEF_IDS.includes(def.id) && sets.includes(def.set)).length;
    const classic = pool(["Classic"]);
    expect(classic).toHaveLength(deckableIn(["Classic"]));
    expect(new Set(classic.map(setOf))).toEqual(new Set(["Classic"]));
    const plus = pool(["Classic+"]);
    // Classic+'s tokens never enter the pool.
    expect(plus).toHaveLength(deckableIn(["Classic+"]));
    expect(new Set(plus.map(setOf))).toEqual(new Set(["Classic+"]));
    expect(pool(["Core"])).toHaveLength(deckableIn(["Core"]));
    expect(pool(["Core", "Classic"])).toHaveLength(deckableIn(["Core", "Classic"]));
    expect(pool(["Meditative"])).toHaveLength(deckableIn(["Meditative"]));
    expect(pool(["Meditative+"])).toHaveLength(deckableIn(["Meditative+"]));
    expect(new Set(pool(["Meditative+"]).map(setOf))).toEqual(new Set(["Meditative+"]));
    expect(pool(["Stinkyscape"])).toHaveLength(deckableIn(["Stinkyscape"]));
    expect(new Set(pool(["Stinkyscape"]).map(setOf))).toEqual(new Set(["Stinkyscape"]));
    // Re-pinned for the Training Grounds release (#2204): its 60 cards, the twenty Legacy cards
    // (#41 to #60) among them, join the pool; its token never does.
    expect(pool(["Training Grounds"])).toHaveLength(deckableIn(["Training Grounds"]));
    expect(new Set(pool(["Training Grounds"]).map(setOf))).toEqual(new Set(["Training Grounds"]));
    // Re-pinned for the Stinkyscape+ release (#3573): its 166 cards join the pool; its 38 tokens never do.
    expect(pool(["Stinkyscape+"])).toHaveLength(deckableIn(["Stinkyscape+"]));
    expect(new Set(pool(["Stinkyscape+"]).map(setOf))).toEqual(new Set(["Stinkyscape+"]));
    // Re-pinned for the Felinors vs Humans release (#5222): its 197 cards join the pool; its 35 tokens never do.
    expect(pool(["Felinors vs Humans"])).toHaveLength(deckableIn(["Felinors vs Humans"]));
    expect(new Set(pool(["Felinors vs Humans"]).map(setOf))).toEqual(new Set(["Felinors vs Humans"]));
    // Re-pinned for the Stinkyscape++ release (#5677): its 43 cards join the pool; its two tokens never do.
    expect(pool(["Stinkyscape++"])).toHaveLength(deckableIn(["Stinkyscape++"]));
    expect(new Set(pool(["Stinkyscape++"]).map(setOf))).toEqual(new Set(["Stinkyscape++"]));
    // Re-pinned for the Vainglorious release (#8144, R8144000): its 219 cards join the pool; its 47 tokens never do.
    expect(pool(["Vainglorious"])).toHaveLength(deckableIn(["Vainglorious"]));
    expect(new Set(pool(["Vainglorious"]).map(setOf))).toEqual(new Set(["Vainglorious"]));
    // Re-pinned for the Vainglorious+ release (#9663): its 22 cards join the pool; its 8 tokens never do.
    expect(pool(["Vainglorious+"])).toHaveLength(deckableIn(["Vainglorious+"]));
    expect(new Set(pool(["Vainglorious+"]).map(setOf))).toEqual(new Set(["Vainglorious+"]));
    expect(pool([])).toHaveLength(
      deckableIn([
        "Core",
        "Classic",
        "Classic+",
        "Meditative",
        "Meditative+",
        "Stinkyscape",
        "Training Grounds",
        "Stinkyscape+",
        "Felinors vs Humans",
        "Stinkyscape++",
        "Vainglorious",
        "Vainglorious+",
      ]),
    );
  });
});

describe("the Jlockeed tag (R278)", () => {
  const REAL: CatalogSnapshot = { version: "core-test", cards: CORE_CATALOG };

  it("R278 offers a Jlockeed chip, and filtering on it keeps Core #13 and #14, Classic #4 and Classic+'s three Jlockeed cards", () => {
    expect(FILTER_TAGS).toContain("Jlockeed");
    expect(filterTagId("Jlockeed")).toBe("db-filter-tag-jlockeed");
    const kept = visiblePool(REAL, null, { ...DEFAULT_FILTER, ownedOnly: false, tags: new Set<Tag>(["Jlockeed"]) }, DEFAULT_SORT);
    // docs/classic-sets.md B2.4: one faction, one tag, Classic #4 with Classic+ #48, #51 and #52 beside
    // Core's two; and once the Meditative set ships (R1420), its #87 and #97 (#97.9 is a token).
    const meditative = setShips("Meditative") ? ["meditative-087", "meditative-097"] : [];
    // Meditative+ (#1187): its #4 Supply Drop, the set's one Jlockeed card.
    const meditativePlus = setShips("Meditative+") ? ["meditativeplus-004"] : [];
    // Stinkyscape (#1884): its #124 to #130.
    const stinkyscape = setShips("Stinkyscape")
      ? ["124", "125", "126", "127", "128", "129", "130"].map((n) => `stinkyscape-${n}`)
      : [];
    // Re-pinned for the Training Grounds release (#2204): its Legacy cards of Core #14 and #13, #45
    // and #48, carry the tag as their Core cards do (R2195003).
    const trainingGrounds = setShips("Training Grounds") ? ["traininggrounds-045", "traininggrounds-048"] : [];
    // Re-pinned for the Stinkyscape+ release (#3573): its #21 and #26 (T-AI-3 and T-AI-4 are tokens).
    const stinkyscapePlus = setShips("Stinkyscape+") ? ["stinkyscapeplus-021", "stinkyscapeplus-026"] : [];
    // Re-pinned for the Felinors vs Humans release (#5222): its #17 and #80.
    const felinorsVsHumans = setShips("Felinors vs Humans") ? ["felinorsvshumans-017", "felinorsvshumans-080"] : [];
    expect([...kept].sort()).toEqual([
      "classic-004",
      "classicplus-048",
      "classicplus-051",
      "classicplus-052",
      "core-013",
      "core-014",
      ...felinorsVsHumans,
      ...meditative,
      ...meditativePlus,
      ...stinkyscape,
      ...stinkyscapePlus,
      ...trainingGrounds,
    ]);
  });
});

// R630: the Card Almanac's shelf and tag chips
describe("the almanac's pool (R630)", () => {
  const REAL: CatalogSnapshot = { version: "almanac-test", cards: CORE_CATALOG };
  /** R1420, R5131000: the catalog's cards of the sets that ship and of the Infinite Assault's, the shelf the almanac shows. */
  const SHOWN: readonly CardDef[] = Object.values(CORE_CATALOG).filter((d) => almanacShows(d.set));

  /** R8851002: the pool with the Infinite Assault switch on. */
  const almanacWhole = (catalog: CatalogSnapshot, f: PoolFilter, sort: PoolSort): readonly string[] =>
    almanacPool(catalog, f, sort, undefined, "en", true);

  it("R630 shows every catalog card, the token included, filtered and sorted like the pool", () => {
    // The token costs 1 and sorts after Bramble Cat, the other 1-cost card, by name.
    expect(almanacPool(CATALOG, DEFAULT_FILTER, DEFAULT_SORT)).toEqual(["x-01", "x-02", TOKEN, ...SORTED.cost.asc.slice(2)]);
    const f = filter({ costs: new Set<CostBucket>(["3", "4"]) });
    expect(almanacPool(CATALOG, f, { key: "name", dir: "desc" })).toEqual(
      visiblePool(CATALOG, null, f, { key: "name", dir: "desc" }),
    );
  });

  it("R630 owns nothing: ownedOnly is not read, and an unowned card is on the shelf", () => {
    expect(almanacPool(CATALOG, filter({ ownedOnly: true }), DEFAULT_SORT)).toEqual(
      almanacPool(CATALOG, filter({ ownedOnly: false }), DEFAULT_SORT),
    );
    expect(almanacPool(CATALOG, DEFAULT_FILTER, DEFAULT_SORT)).toContain(UNOWNED);
  });

  it("R630 the Token chip keeps the tokens and nothing else", () => {
    expect(almanacPool(CATALOG, filter({ tags: new Set<Tag>(["Token"]) }), DEFAULT_SORT)).toEqual([TOKEN]);
    const tokens = almanacWhole(REAL, filter({ tags: new Set<Tag>(["Token"]) }), DEFAULT_SORT);
    // R674: every token but Glitch; R1420, R5131000: of the sets the almanac shows.
    const realTokens = SHOWN.filter((d) => d.token && d.id !== GLITCH_DEF_ID);
    expect(tokens).toHaveLength(realTokens.length);
    expect(new Set(tokens)).toEqual(new Set(realTokens.map((d) => d.id)));
  });

  it("R630 the AI chip keeps the AI tokens", () => {
    const ai = almanacPool(REAL, filter({ tags: new Set<Tag>(["AI"]) }), DEFAULT_SORT);
    expect(ai.length).toBeGreaterThan(0);
    for (const id of ai) expect(CORE_CATALOG[id]?.tags, id).toContain("AI");
  });

  it("R630 shows the whole real catalog, the deck builder's pool plus every token and the Infinite Assault's cards (Glitch excepted, R674)", () => {
    const all = almanacWhole(REAL, DEFAULT_FILTER, DEFAULT_SORT);
    expect([...all].sort()).toEqual(SHOWN.map((d) => d.id).filter((id) => id !== GLITCH_DEF_ID).sort());
    const deckable = visiblePool(REAL, null, DEFAULT_FILTER, DEFAULT_SORT);
    // R5131000: no deck holds an Infinite Assault card (R1846001), so the almanac shows them all beyond the pool,
    // and R5497000: nor the Dormant Starship, which only a rule makes.
    expect(all.length - deckable.length).toBe(
      SHOWN.filter((d) => (d.token || !setShips(d.set) || RULE_MADE_DEF_IDS.includes(d.id)) && d.id !== GLITCH_DEF_ID).length,
    );
  });

  it("R1420 shows no card of a set that has not shipped, on the almanac's shelf or in the deck builder's pool", () => {
    const base = CORE_CATALOG["core-002"];
    if (base === undefined) throw new Error("no core-002 in the catalog");
    // A set that has not shipped: Meditative+ until its patch (issue #1187, R1178000), and from then on
    // Boss, which is reserved (§5) and ships no card.
    const unshipped: SetName = setShips("Meditative+") ? "Boss" : "Meditative+";
    const building: CardDef = { ...base, id: "unshipped-002", index: "2", set: unshipped, name: "Set being built" };
    const token: CardDef = { ...building, id: "unshipped-002-1", index: "2.1", token: true, tags: ["Token"], rarity: "Token" };
    const withSet: CatalogSnapshot = {
      version: "r1420-test",
      cards: { ...CORE_CATALOG, [building.id]: building, [token.id]: token },
    };
    for (const f of [DEFAULT_FILTER, filter({ tags: new Set<Tag>(["Token"]) }), filter({ ownedOnly: false })]) {
      expect(almanacPool(withSet, f, DEFAULT_SORT)).not.toContain(building.id);
      expect(almanacPool(withSet, f, DEFAULT_SORT)).not.toContain(token.id);
      expect(visiblePool(withSet, null, f, DEFAULT_SORT)).not.toContain(building.id);
    }
    expect(visiblePool(withSet, { [building.id]: 1 }, filter({ ownedOnly: true }), DEFAULT_SORT)).not.toContain(building.id);
    expect(almanacPool(withSet, DEFAULT_FILTER, DEFAULT_SORT)).toEqual(almanacPool(REAL, DEFAULT_FILTER, DEFAULT_SORT));
    expect(setShips(unshipped)).toBe(false);
    expect(setShips("Core")).toBe(true);
  });

  it("R674 Glitch is in neither the almanac's pool nor the deck builder's, under any filter", () => {
    expect(CORE_CATALOG[GLITCH_DEF_ID]).toBeDefined();
    for (const f of [DEFAULT_FILTER, filter({ tags: new Set<Tag>(["Token"]) }), filter({ ownedOnly: false })]) {
      expect(almanacPool(REAL, f, DEFAULT_SORT)).not.toContain(GLITCH_DEF_ID);
      expect(visiblePool(REAL, null, f, DEFAULT_SORT)).not.toContain(GLITCH_DEF_ID);
    }
    // An owned Glitch (a collection the server could never send) still stays out of the pool.
    expect(visiblePool(REAL, { [GLITCH_DEF_ID]: 1 }, filter({ ownedOnly: true }), DEFAULT_SORT)).not.toContain(GLITCH_DEF_ID);
    // And with no token flag on it at all, the pool still leaves it out.
    const glitch = CORE_CATALOG[GLITCH_DEF_ID];
    if (glitch === undefined) throw new Error("no Glitch in the catalog");
    const untokened: CardDef = { ...glitch, token: false, tags: [] };
    const bare: CatalogSnapshot = { version: "glitch-test", cards: { [GLITCH_DEF_ID]: untokened } };
    expect(visiblePool(bare, null, filter({ ownedOnly: false }), DEFAULT_SORT)).toEqual([]);
    expect(almanacPool(bare, DEFAULT_FILTER, DEFAULT_SORT)).toEqual([]);
  });

  it("R630 offers a chip for every tag a catalog card carries: the deck builder's, then Prime, AI, Other-Origins, Starship, the Assault's, Golem and Token", () => {
    expect([...ALMANAC_TAGS]).toEqual([...FILTER_TAGS, "Prime", "AI", "Other-Origins", "Starship", ...ASSAULT_TAGS, "Golem", "Currency", "Valor", "Token"]);
    // R1420, R1381: the chips are the tags the cards of the shipped sets carry, and R5131000 the Infinite
    // Assault's; a set being built adds its tags when it ships.
    const carried = new Set(SHOWN.filter((d) => d.id !== GLITCH_DEF_ID).flatMap((d) => d.tags));
    expect(new Set(ALMANAC_CHIP_TAGS)).toEqual(carried);
    expect(filterTagId("Token")).toBe("db-filter-tag-token");
    expect(filterTagId("AI")).toBe("db-filter-tag-ai");
  });

  it("R5131000 shows the Infinite Assault's cards and tokens, with a set chip and its tags' chips, filed after the sets that ship; never Boss's, Boss-X's or a deck's", () => {
    const assault = Object.values(CORE_CATALOG).filter((d) => d.set === "Infinite Assault");
    expect(assault.filter((d) => !d.token)).toHaveLength(240);
    expect(assault.some((d) => d.token)).toBe(true);
    expect(setShips("Infinite Assault")).toBe(false);
    // The shelf: every card and token of the set, under any filter that keeps them.
    const all = almanacWhole(REAL, DEFAULT_FILTER, DEFAULT_SORT);
    for (const d of assault) expect(all, d.id).toContain(d.id);
    const bySet = almanacWhole(REAL, filter({ sets: new Set<SetName>(["Infinite Assault"]) }), DEFAULT_SORT);
    expect([...bySet].sort()).toEqual(assault.map((d) => d.id).sort());
    // Boss and Boss-X, the other single-player sets, stay off; and no deck builder's pool holds the set (R1846001).
    expect(almanacShows("Boss")).toBe(false);
    expect(almanacShows("Boss-X")).toBe(false);
    const deckable = visiblePool(REAL, null, filter({ ownedOnly: false }), DEFAULT_SORT);
    for (const d of assault) expect(deckable, d.id).not.toContain(d.id);
    // The set chips: the deck builder's, then the Infinite Assault's, which the deck builder never offers.
    expect([...ALMANAC_SETS]).toEqual([...SHIPPED_SETS, "Infinite Assault"]);
    expect([...FILTER_SETS]).not.toContain("Infinite Assault");
    expect(filterSetId("Infinite Assault")).toBe("db-filter-set-infinite-assault");
    // The tag chips: R4596000's doctrines and Commander are the almanac's now, and still never the deck builder's.
    for (const tag of ASSAULT_TAGS) {
      expect(ALMANAC_CHIP_TAGS, tag).toContain(tag);
      expect(DECK_CHIP_TAGS, tag).not.toContain(tag);
    }
    // The "set" sort files the set after every set that ships, both ways round.
    const sorted = almanacWhole(REAL, DEFAULT_FILTER, { key: "set", dir: "asc" });
    const firstAssault = sorted.findIndex((id) => CORE_CATALOG[id]?.set === "Infinite Assault");
    expect(sorted.slice(firstAssault).every((id) => CORE_CATALOG[id]?.set === "Infinite Assault")).toBe(true);
    const reversed = almanacWhole(REAL, DEFAULT_FILTER, { key: "set", dir: "desc" });
    expect(reversed.slice(0, assault.length).every((id) => CORE_CATALOG[id]?.set === "Infinite Assault")).toBe(true);
  });

  it("R8851002 leaves the Infinite Assault's cards, set chip and own tag chips out until the switch shows them, and nothing else", () => {
    const hidden = almanacPool(REAL, DEFAULT_FILTER, DEFAULT_SORT);
    const whole = almanacWhole(REAL, DEFAULT_FILTER, DEFAULT_SORT);
    expect(hidden).toEqual(whole.filter((id) => CORE_CATALOG[id]?.set !== "Infinite Assault"));
    expect(hidden.length).toBeLessThan(whole.length);
    expect([...almanacSets(false)]).toEqual([...SHIPPED_SETS]);
    expect([...almanacSets(true)]).toEqual([...ALMANAC_SETS]);
    const carried = new Set(hidden.flatMap((id) => CORE_CATALOG[id]?.tags ?? []));
    expect([...ALMANAC_SHIPPED_CHIP_TAGS]).toEqual(ALMANAC_CHIP_TAGS.filter((tag) => carried.has(tag)));
    expect(ALMANAC_SHIPPED_CHIP_TAGS).not.toContain("Hallucination");
    // A tag a shipped card carries too keeps its chip.
    expect(ALMANAC_SHIPPED_CHIP_TAGS).toContain("Token");
  });

  it("R8851002 keepOffered turns off a set or tag chip no longer offered, included or excluded, and keeps the rest", () => {
    const chosen = filter({
      sets: new Set<SetName>(["Core", "Infinite Assault"]),
      excludedSets: new Set<SetName>(["Infinite Assault"]),
      tags: new Set<Tag>(["Human", "Hallucination", "Faction"]),
      excludedTags: new Set<Tag>(["Batch", "Book"]),
      search: "a",
    });
    const kept = keepOffered(chosen, almanacSets(false), ALMANAC_SHIPPED_CHIP_TAGS);
    expect([...kept.sets]).toEqual(["Core"]);
    expect([...kept.excludedSets]).toEqual([]);
    expect([...kept.tags]).toEqual(["Human"]);
    expect([...kept.excludedTags]).toEqual(["Book"]);
    expect(kept.search).toBe("a");
  });
});

// R1380, R1381: the chips follow what ships
describe("the chips follow what ships (R1380, R1381)", () => {
  const fixture = (id: string, set: SetName, tags: Tag[]): CardDef => ({ ...def({ id, index: "1", name: id, type: "Unit", rarity: "Common", cost: 1, tags }), set });

  it("R1380 the set chips are the sets that ship, Meditative's only once it ships", () => {
    expect([...FILTER_SETS]).toEqual([...SHIPPED_SETS]);
    expect(FILTER_SETS.includes("Meditative")).toBe(setShips("Meditative"));
    expect(filterSetId("Meditative")).toBe("db-filter-set-meditative");
  });

  it("R1178000 the Meditative+ set has a chip and lends its tags, Potion included, once it ships (v0.4.0)", () => {
    expect(FILTER_SETS.includes("Meditative+")).toBe(setShips("Meditative+"));
    expect(setShips("Meditative+")).toBe(true);
    expect(filterSetId("Meditative+")).toBe("db-filter-set-meditative-plus");
    expect(FILTER_TAGS).toContain("Potion");
    expect(filterTagId("Potion")).toBe("db-filter-tag-potion");
    const potion = fixture("mp-11", "Meditative+", ["Potion", "Human"]);
    expect([...shippedTags(["Human", "Potion"], [potion])]).toEqual(setShips("Meditative+") ? ["Human", "Potion"] : []);
    expect([...shippedTags(["Human", "Potion"], [fixture("c-1", "Core", ["Potion"])])]).toEqual(["Potion"]);
  });

  it("R1857000 the Stinkyscape set has a chip and lends its tags, its own included, once it ships", () => {
    // The third held set (issue #1836), sixth in the catalog order.
    expect(setShips("Stinkyscape")).toBe(true);
    expect(FILTER_SETS.includes("Stinkyscape")).toBe(true);
    expect(filterSetId("Stinkyscape")).toBe("db-filter-set-stinkyscape");
    const own: Tag[] = ["Drone Core", "Weapon", "Swarm"];
    const drone = fixture("s-27", "Stinkyscape", ["Drone Core", "Human"]);
    expect([...shippedTags(["Human", ...own], [drone])]).toEqual(["Human", "Drone Core"]);
    expect([...shippedTags(["Human", ...own], [fixture("c-1", "Core", own)])]).toEqual(own);
    // The bundled catalog's shipped cards carry the first two; R7619000: no card carries Swarm since
    // issue #7619, so neither list offers it.
    for (const tag of ["Drone Core", "Weapon"] as const) expect(DECK_CHIP_TAGS.includes(tag), tag).toBe(true);
    for (const tag of ["Drone Core", "Weapon"] as const) expect(ALMANAC_CHIP_TAGS.includes(tag), tag).toBe(true);
    expect(DECK_CHIP_TAGS.includes("Swarm")).toBe(false);
    expect(ALMANAC_CHIP_TAGS.includes("Swarm")).toBe(false);
  });

  it("R2511000 the Legacy chip keeps the twenty Training Grounds Legacy cards, each named after its Core card", () => {
    expect(DECK_CHIP_TAGS.includes("Legacy")).toBe(true);
    expect(ALMANAC_CHIP_TAGS.includes("Legacy")).toBe(true);
    const real: CatalogSnapshot = { version: "core-test", cards: CORE_CATALOG };
    const kept = visiblePool(real, null, { ...DEFAULT_FILTER, ownedOnly: false, tags: new Set<Tag>(["Legacy"]) }, DEFAULT_SORT);
    const ids = Array.from({ length: 20 }, (_, n) => `traininggrounds-0${String(41 + n)}`);
    expect([...kept].sort()).toEqual(ids);
    for (const id of ids) expect(CORE_CATALOG[id]?.name.startsWith("Legacy: "), id).toBe(true);
    expect(CORE_CATALOG["traininggrounds-041"]?.name).toBe(`Legacy: ${CORE_CATALOG["core-002"]?.name ?? ""}`);
  });

  it("R5524000 Resource gets a chip in both lists, since Spice, a card a deck may hold, carries it", () => {
    // The other Resources are tokens, which the deck builder never offers.
    const shipped = Object.values(CORE_CATALOG).filter((d) => setShips(d.set));
    const resources = shipped.filter((d) => d.tags.includes("Resource"));
    // The Stinkyscape+ release (#3573) adds the Warhero Token (R3548002), and the Stinkyscape++ release (#5677)
    // Water and Heavy Water (R5680002).
    expect(resources.map((d) => d.name).sort()).toEqual([
      "Axnit",
      "Gellium",
      "Heavy Water",
      "Korrelite",
      "Narcor",
      "Red Narcor",
      "Reknite",
      "Spice",
      "Warhero Token",
      "Water",
    ]);
    const tokens = resources.filter((d) => d.name !== "Spice");
    expect(tokens.every((d) => d.token && d.tags.includes("Token"))).toBe(true);
    expect(resources.find((d) => d.name === "Spice")?.token).toBe(false);
    expect(DECK_CHIP_TAGS).toContain("Resource");
    expect(ALMANAC_CHIP_TAGS).toContain("Resource");
    expect(filterTagId("Resource")).toBe("db-filter-tag-resource");
  });

  it("R4596000 the Infinite Assault's eight doctrines and Commander are Almanac chips, never the deck builder's, each with an id of its own", () => {
    expect([...ASSAULT_TAGS]).toEqual(["Hallucination", "Overclock", "Batch", "Recursion", "Jailbreak", "Firewall", "Scraper", "Singularity", "Commander"]);
    for (const tag of ASSAULT_TAGS) {
      expect(ALMANAC_TAGS, tag).toContain(tag);
      // R1846001: no deck holds a single-player card, so the deck builder offers none of its tags.
      expect(FILTER_TAGS, tag).not.toContain(tag);
    }
    // Each is carried by the set's cards (IA11), and once the set is shown its chips are every tag its cards carry.
    const assault = Object.values(CORE_CATALOG).filter((d) => d.set === "Infinite Assault");
    const carried = new Set(assault.flatMap((d) => d.tags));
    for (const tag of ASSAULT_TAGS) expect(carried.has(tag), tag).toBe(true);
    expect(new Set(shippedTags(ALMANAC_TAGS, assault.map((d) => ({ ...d, set: "Core" as SetName }))))).toEqual(new Set(assault.flatMap((d) => d.tags)));
    const ids = ASSAULT_TAGS.map((tag) => filterTagId(tag));
    expect(ids[0]).toBe("db-filter-tag-hallucination");
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("R8851000 no chip names a tag issue #8851 took off every card, and no card carries one", () => {
    const gone: Tag[] = ["Automa-α", "Automa-β", "Automa-γ", "Automa-δ", "Automa-Ω", "Automa-ζ", "Faction", "Paperclip", "Roll-Lock", "War Doctrine", "Minion"];
    for (const tag of gone) {
      expect(FILTER_TAGS, tag).not.toContain(tag);
      expect(ALMANAC_TAGS, tag).not.toContain(tag);
      expect(Object.values(CORE_CATALOG).filter((d) => d.tags.includes(tag)).map((d) => d.id), tag).toEqual([]);
    }
  });

  it("R3572000 a tag's Greek letter reads as its name in a chip id", () => {
    const ids = (["Automa-α", "Automa-β", "Automa-γ", "Automa-δ", "Automa-Ω"] as const).map((tag) => filterTagId(tag));
    expect(ids).toEqual(["db-filter-tag-automa-alpha", "db-filter-tag-automa-beta", "db-filter-tag-automa-gamma", "db-filter-tag-automa-delta", "db-filter-tag-automa-omega"]);
    expect(filterTagId("Automa-ζ")).toBe("db-filter-tag-automa-zeta");
    expect(slugOf("Mindustrial")).toBe("mindustrial");
  });

  it("R3038000 the Starship tag, the Dormant Starship's and the twenty Terminus Starships' alone, gets a chip in the almanac's list only", () => {
    // The Dormant Starship is no card a deck may hold: only a rule makes it (R1857001); the Terminus
    // Starships are tokens too (the Stinkyscape+ release, #3573).
    const shipped = Object.values(CORE_CATALOG).filter((d) => setShips(d.set));
    const starships = shipped.filter((d) => d.tags.includes("Starship"));
    expect(starships.map((d) => d.id).sort()).toEqual(
      [
        "stinkyscape-t-dormant-starship",
        ...[
          "ark-of-ashes",
          "dying-ember",
          "heat-death-pilgrim",
          "entropys-wake",
          "red-giant-requiem",
          "cold-exodus",
          "omega-drift",
          "farthest-shore",
          "nightfall-covenant",
          "vacuum-psalm",
          "last-light",
          "ashen-skiff",
          "final-ferry",
          "dusk-tender",
          "cinder-barge",
          "grave-horizon",
          "long-goodbye",
          "cold-sun",
          "final-harvest",
          "starless-hymn",
        ].map((name) => `stinkyscapeplus-t-terminus-starship-${name}`),
      ].sort(),
    );
    // The Dormant Starship is printed as no token (only R1857001 keeps it out of a deck); the ten are.
    expect(starships.filter((d) => d.id.startsWith("stinkyscapeplus-")).every((d) => d.token)).toBe(true);
    expect(FILTER_TAGS).not.toContain("Starship");
    expect(DECK_CHIP_TAGS).not.toContain("Starship");
    expect(ALMANAC_CHIP_TAGS).toContain("Starship");
  });

  it("R1381 a tag chip shows while a card that ships carries it", () => {
    expect([...shippedTags(FILTER_TAGS, [fixture("c-1", "Core", ["Wincon", "Human"])])]).toEqual(["Human", "Wincon"]);
    // A set that has not shipped lends no tag; once it ships its tag gets its chip.
    expect([...shippedTags(FILTER_TAGS, [fixture("m-1", "Meditative", ["Wincon"])])]).toEqual(setShips("Meditative") ? ["Wincon"] : []);
    // Glitch lends none (R674).
    expect([...shippedTags(FILTER_TAGS, [{ ...fixture(GLITCH_DEF_ID, "Classic", ["Wincon"]) }])]).toEqual([]);
    expect([...shippedTags(FILTER_TAGS, [])]).toEqual([]);
  });

  it("R1381 both lists of chips are their full list less the tags no card they show carries", () => {
    const carriedBy = (shows: (set: SetName) => boolean): Set<Tag> =>
      new Set(
        Object.values(CORE_CATALOG)
          .filter((d) => shows(d.set) && d.id !== GLITCH_DEF_ID)
          .flatMap((d) => d.tags),
      );
    const carried = carriedBy(setShips);
    expect([...DECK_CHIP_TAGS]).toEqual(FILTER_TAGS.filter((tag) => carried.has(tag)));
    // R5131000: the almanac's are the tags of every set it shows, the Infinite Assault's among them.
    const shown = carriedBy(almanacShows);
    expect([...ALMANAC_CHIP_TAGS]).toEqual(ALMANAC_TAGS.filter((tag) => shown.has(tag)));
    // Wincon is in the full list now and in the chips only once a shipped card carries it.
    expect(FILTER_TAGS).toContain("Wincon");
    expect(DECK_CHIP_TAGS.includes("Wincon")).toBe(carried.has("Wincon"));
  });
});

// Issue #3734: the Collection's grid shares this logic (R3734000).
describe("the Collection's keyword chips, sorts and ownership (issue #3734)", () => {
  const BUNDLED_CATALOG: CatalogSnapshot = { version: "bundled", cards: CORE_CATALOG };
  const SHELF = poolFrom(BUNDLED_CATALOG, null);
  const setIndex = (id: string): number => SHIPPED_SETS.indexOf(CORE_CATALOG[id]?.set ?? "Core");
  const keep = (over: Partial<PoolFilter>): string[] => ALL_IDS.filter((id) => matchesFilter(card(id), filter(over)));

  it("R3734000 FILTER_KEYWORDS lists, in string order, each keyword a shipped card prints, a Token or Glitch card's alone left out", () => {
    expect(FILTER_KEYWORDS.length).toBeGreaterThan(5);
    expect([...FILTER_KEYWORDS]).toEqual([...FILTER_KEYWORDS].sort());
    expect(new Set(FILTER_KEYWORDS).size).toBe(FILTER_KEYWORDS.length);
    const printed = new Set(
      SHELF.flatMap((id) => {
        const def = CORE_CATALOG[id];
        return def === undefined ? [] : [...def.base.keywords, ...def.radiant.keywords].map((keyword) => keyword.kind);
      }),
    );
    expect(new Set(FILTER_KEYWORDS)).toEqual(printed);
    expect(FILTER_KEYWORDS).toContain("Taunt");
  });

  it("R3734000 the keyword chips OR within the group, on either face, and AND across groups", () => {
    expect(keep({ keywords: new Set(["Taunt"]) })).toEqual(["x-02"]);
    expect(keep({ keywords: new Set(["Lifesteal"]) })).toEqual(["x-02"]);
    expect(keep({ keywords: new Set(["Taunt", "Charge"]) })).toEqual(["x-02", "x-04", "x-08"]);
    expect(keep({ keywords: new Set(["Charge"]), types: new Set<CardType>(["Spell"]) })).toEqual([]);
    expect(keep({ keywords: new Set(["Charge"]), types: new Set<CardType>(["Unit"]), costs: new Set<CostBucket>(["3"]) })).toEqual(["x-08"]);
    expect(keep({ keywords: new Set() })).toEqual(ALL_IDS);
  });

  it("R3734000 sort 'set' follows the order the sets ship, and 'desc' reverses it", () => {
    const asc = sortPool(SHELF, BUNDLED_CATALOG, { key: "set", dir: "asc" }).map(setIndex);
    expect(asc).toEqual([...asc].sort((left, right) => left - right));
    expect(new Set(asc).size).toBeGreaterThan(1);
    const desc = sortPool(SHELF, BUNDLED_CATALOG, { key: "set", dir: "desc" }).map(setIndex);
    expect(desc).toEqual([...desc].sort((left, right) => right - left));
  });

  it("R3734000 sort 'newest' puts a card of the latest patch first, and 'desc' reverses it", () => {
    const latest = [...PATCH_LOG].reverse().find((patch) => patch.changes.some((change) => SHELF.includes(change.id)));
    expect(latest).toBeDefined();
    const ids = new Set(latest?.changes.map((change) => change.id));
    const ascFirst = sortPool(SHELF, BUNDLED_CATALOG, { key: "newest", dir: "asc" })[0] ?? "";
    expect(ids.has(ascFirst)).toBe(true);
    const descLast = sortPool(SHELF, BUNDLED_CATALOG, { key: "newest", dir: "desc" }).at(-1) ?? "";
    expect(ids.has(descLast)).toBe(true);
  });

  it("R3734000 the ownership chips are all, owned and missing, in that order", () => {
    expect([...OWNERSHIPS]).toEqual(["all", "owned", "missing"]);
  });

  it("R3734000 collectionPool with 'all' holds every id of the shelf, and 'owned' and 'missing' split it exactly", () => {
    const have = new Set(owned(ALL_IDS));
    const all = collectionPool(ALL_IDS, CATALOG, have, "all", DEFAULT_FILTER, DEFAULT_SORT);
    expect([...all].sort()).toEqual([...ALL_IDS].sort());
    const mine = collectionPool(ALL_IDS, CATALOG, have, "owned", DEFAULT_FILTER, DEFAULT_SORT);
    const lacking = collectionPool(ALL_IDS, CATALOG, have, "missing", DEFAULT_FILTER, DEFAULT_SORT);
    expect(lacking).toEqual([UNOWNED]);
    expect(mine).toEqual(all.filter((id) => id !== UNOWNED));
    expect([...mine, ...lacking].sort()).toEqual([...all].sort());
  });

  it("R3734000 collectionPool never reads ownedOnly, and filters and sorts as the pool does", () => {
    const have = new Set(owned(ALL_IDS));
    const on = collectionPool(ALL_IDS, CATALOG, have, "all", filter({ ownedOnly: true }), DEFAULT_SORT);
    const off = collectionPool(ALL_IDS, CATALOG, have, "all", filter({ ownedOnly: false }), DEFAULT_SORT);
    expect(on).toEqual(off);
    expect(collectionPool(ALL_IDS, CATALOG, have, "all", filter({ search: "cat" }), DEFAULT_SORT)).toEqual(["x-02"]);
    expect(collectionPool(ALL_IDS, CATALOG, have, "owned", DEFAULT_FILTER, { key: "name", dir: "desc" })).toEqual(
      owned(SORTED.name.desc),
    );
  });
});

// Issue #4203: a search term shaped like a stat line matches the base face's printed stats.
describe("searchMatches stat terms (#4203)", () => {
  const threeFour = def({ id: "s-34", index: "900", name: "Stat Plain", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 3, health: 4 } });
  const threeFourTaunt = def({ id: "s-34t", index: "901", name: "Stat Guard", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 3, health: 4, keywords: [{ kind: "Taunt" }], text: "Taunt" } });
  const fiveOne = def({ id: "s-51", index: "902", name: "Stat Striker", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 5, health: 1 } });
  const threeZero = def({ id: "s-30", index: "903", name: "Stat Wall", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 3, health: 0 } });
  const twoFour = def({ id: "s-24", index: "904", name: "Stat Off", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 2, health: 4 } });
  const threeFive = def({ id: "s-35", index: "905", name: "Stat Taller", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 3, health: 5 } });
  const fiveFour = def({ id: "s-54", index: "906", name: "Stat Heavy", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 5, health: 4 } });
  const twelveOne = def({ id: "s-121", index: "907", name: "Stat Giant", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 12, health: 1 } });
  const fiveFiveText = def({ id: "s-55t", index: "908", name: "Stat Printer", type: "Unit", rarity: "Common", cost: 3,
    base: { attack: 5, health: 5, text: "Cry: write 3/4 on this card" } });

  it("#4203 3/4 matches only the 3/4 unit", () => {
    expect(searchMatches(threeFour, "3/4")).toBe(true);
    expect(searchMatches(threeFourTaunt, "3/4")).toBe(true);
    expect(searchMatches(card("x-02"), "3/4")).toBe(false);
    expect(searchMatches(card("x-10"), "3/4")).toBe(false);
    expect(searchMatches(card("x-03"), "3/4")).toBe(false);
  });

  it("#4203 3+/4- bounds both sides", () => {
    for (const kept of [threeFour, threeFourTaunt, fiveOne, threeZero]) {
      expect(searchMatches(kept, "3+/4-"), kept.id).toBe(true);
    }
    expect(searchMatches(twoFour, "3+/4-")).toBe(false);
    expect(searchMatches(threeFive, "3+/4-")).toBe(false);
    expect(searchMatches(card("x-03"), "0+/5+")).toBe(false);
  });

  it("#4203 3+/4 and 3/4- each bound one side", () => {
    expect(searchMatches(threeFour, "3+/4")).toBe(true);
    expect(searchMatches(fiveFour, "3+/4")).toBe(true);
    expect(searchMatches(twoFour, "3+/4")).toBe(false);
    expect(searchMatches(threeFive, "3+/4")).toBe(false);
    expect(searchMatches(threeFour, "3/4-")).toBe(true);
    expect(searchMatches(threeZero, "3/4-")).toBe(true);
    expect(searchMatches(threeFive, "3/4-")).toBe(false);
    expect(searchMatches(fiveFour, "3/4-")).toBe(false);
  });

  it("#4203 multi-digit stats", () => {
    expect(searchMatches(card("x-04"), "10/10")).toBe(true);
    expect(searchMatches(card("x-04"), "10/11")).toBe(false);
    expect(searchMatches(twelveOne, "12+/1-")).toBe(true);
    expect(searchMatches(twelveOne, "11+/1-")).toBe(true);
    expect(searchMatches(twelveOne, "11/1")).toBe(false);
    expect(searchMatches(twelveOne, "13+/1-")).toBe(false);
    expect(searchMatches(twelveOne, "12+/0-")).toBe(false);
  });

  it("#4203 a stat term ANDs with a text term", () => {
    expect(searchMatches(threeFourTaunt, "3/4 taunt")).toBe(true);
    expect(matchesFilter(threeFourTaunt, filter({ search: "3/4 taunt" }))).toBe(true);
    expect(searchMatches(threeFourTaunt, "3/4 lifesteal")).toBe(false);
    expect(searchMatches(card("x-02"), "2/3 taunt")).toBe(true);
    expect(searchMatches(card("x-02"), "3/4 taunt")).toBe(false);
  });

  it("#4203 malformed terms fall back to the text match and never throw", () => {
    for (const term of ["3/", "/4", "3//4", "x/y", "3+-/4"]) {
      expect(() => searchMatches(card("x-01"), term), term).not.toThrow();
      expect(ALL_IDS.filter((id) => searchMatches(card(id), term)), term).toEqual([]);
    }
  });

  it("#4203 a stat term ignores card text containing 3/4", () => {
    expect(searchMatches(fiveFiveText, "3/4")).toBe(false);
    expect(searchMatches(fiveFiveText, "5/5")).toBe(true);
  });
});

describe("searchMatches apostrophes and accents (#5769)", () => {
  afterEach(resetLocaleForTests);
  const foundInCatalog = (query: string): string[] =>
    Object.values(CORE_CATALOG)
      .filter((def) => searchMatches(def, query))
      .map((def) => def.id);

  it("#5769 a straight and a curly apostrophe find the same cards, Jlockeed’s Forever War among them", () => {
    const straight = foundInCatalog("jlockeed's");
    expect(foundInCatalog("jlockeed\u2019s")).toEqual(straight);
    expect(straight).toEqual(
      expect.arrayContaining(["stinkyscapeplus-026", "meditative-097", "meditative-097-9", "classicplus-048", "classicplus-051"]),
    );
  });

  it("#5769 ky’s finds every KY's card", () => {
    const kys = Object.values(CORE_CATALOG)
      .filter((def) => def.name.startsWith("KY's"))
      .map((def) => def.id);
    expect(kys.length).toBeGreaterThan(0);
    const curly = foundInCatalog("ky\u2019s");
    expect(curly).toEqual(expect.arrayContaining(kys));
    expect(curly).toEqual(foundInCatalog("ky's"));
  });

  it("#5769 a name with a curly apostrophe is found by a straight one", () => {
    expect(foundInCatalog("yeah i'm")).toContain("stinkyscapeplus-030");
    expect(foundInCatalog("YEAH I\u2019M")).toContain("stinkyscapeplus-030");
    expect(foundInCatalog("van'spacechief")).toContain("stinkyscapeplus-162");
  });

  it("#5769 montana and montaña both find Montaña Giant", () => {
    for (const query of ["montana", "monta\u00F1a", "MONTA\u00D1A", "montan\u0303a"]) {
      expect(foundInCatalog(query), query).toContain("meditative-074");
    }
  });

  it("#5769 every apostrophe mark finds what the straight one finds", () => {
    const straight = foundInCatalog("jlockeed's");
    for (const mark of ["\u2018", "\u02BC", "\u2032", "\u00B4", "\uFF07"]) {
      expect(foundInCatalog(`jlockeed${mark}s`), `U+${mark.codePointAt(0)?.toString(16)}`).toEqual(straight);
    }
  });

  it("#5769 the filter reads the same fold", () => {
    const forever = CORE_CATALOG["stinkyscapeplus-026"];
    if (forever === undefined) throw new Error("the catalog has no stinkyscapeplus-026");
    expect(matchesFilter(forever, filter({ search: "jlockeed's" }))).toBe(true);
    expect(matchesFilter(forever, filter({ search: "jlockeed\u2019s" }))).toBe(true);
  });

  it("#5769 under zh-CN the English apostrophe fold still holds", async () => {
    await setLocale("zh-CN");
    expect(foundInCatalog("jlockeed\u2019s")).toContain("stinkyscapeplus-026");
    expect(foundInCatalog("jlockeed's")).toContain("stinkyscapeplus-026");
  });
});
