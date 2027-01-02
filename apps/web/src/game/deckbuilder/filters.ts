// The deck builder's browse semantics: which pool cards a filter keeps, the sort order, the deck's mana curve and
// its list tiles' order. Pure and the only place these live: components render what this returns
// (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface D). No rule lives here: ownership comes from `poolFrom` (which drops Tokens,
// L3), deck legality is `@jackioh/validator`'s alone; a filter only hides. The workshop saves its filter and sort
// per device (`savedBrowse.ts`, #263).
// The Card Almanac (R630) browses with the same filter and sort over `almanacPool` (every catalog card, tokens
// included: L3's reason is a deck's) and its `ALMANAC_TAGS`.
// Chips follow what ships (R1380, R1381): `SHIPPED_SETS`, and a tag chip shows only while a shipped card carries it
// (`shippedTags`). The almanac's are its open tab's (R10561001).
// R8851000: the tags the great tag removal took off every card have no chip, and `keepOffered` drops one a filter names.

import { CATALOG } from "@jackioh/cards";
import {
  SHIPPED_SETS,
  setShips,
  fillParams,
  type CardCost,
  type CardDef,
  type CardType,
  type KeywordKind,
  type Rarity,
  type SetName,
  type Tag,
} from "@jackioh/shared";
import type { CatalogSnapshot, Collection } from "@jackioh/validator";

import { CARD_CLASSES, classOf, type CardClass } from "../../cards/cardClass.ts";
import { readerDef, readerName, readerTerms, type ReaderTerms } from "../../cards/chinese.ts";
import { isGlitch } from "../../cards/glitch.ts";
import { getLocale, nameCollator, type Locale } from "../../i18n/i18n.ts";
import { foldForSearch } from "../../i18n/searchFold.ts";
import { PATCH_LOG } from "../../patches/ribbon.ts";
import { poolFrom } from "./loadout.ts";
import { ALMANAC_SETS, almanacSets, almanacShelf, type CardTab } from "./shelf.ts";

/** Cost filter chips and mana-curve buckets: every price from 6 up (Classic+ #64's 10, Ceaseless
 *  Void's 100) shares "6+". */
export type CostBucket = "0" | "1" | "2" | "3" | "4" | "5" | "6+" | "X";

export const COST_BUCKETS: readonly CostBucket[] = ["0", "1", "2", "3", "4", "5", "6+", "X"];

export const CURVE_TOP = 6;

export const FILTER_TYPES: readonly CardType[] = ["Unit", "Spell", "Field Spell", "Trap", "Field Trap"];

/** Every tag a deckable card can carry. "Token" is left out: the pool never offers a Token. */
export const FILTER_TAGS: readonly Tag[] = [
  "Human",
  "Felinor",
  "KY",
  "CN",
  "Fruit",
  "Call to Chaos",
  "Quickdraw",
  // R278: Core #13 and #14's, and Classic+ #48, #51 and #52's.
  "Jlockeed",
  // Every "Book of …" card, and Classic+ #12 and #13. "AI" is left out: only the AI tokens carry it.
  "Book",
  "Pancake",
  "Plague",
  // Classic+ #37, #38 and #46, and Classic #80. "Prime" is left out: only the Prime tokens carry it.
  "Catalyst",
  "Acclaimed",
  // The Meditative set's (R1381): #8 and #20, which win the game another way (R1420's set).
  "Wincon",
  // The Meditative+ set's (R1178000): M+ #11 to #13, the Living Potions, and the potions #16 crafts.
  "Potion",
  // R1837000: Core #100, Classic #90, Classic+ #32 and Core #26 to #29, the Jelly Beans.
  // "Other-Origins" is left out: only Classic+ #32's three tokens carry it.
  "Terminus",
  "Quest",
  "Otherworldly",
  "Jelly Bean",
  // The Stinkyscape set's (R1857000, R1883000): #27 to #36 the Drone Cores and the Weapons. "Swarm"
  // is left out: no card carries it since issue #7619 (R7619000).
  "Drone Core",
  "Weapon",
  // R2511000: Training Grounds #41 to #60, the Legacy cards.
  "Legacy",
  // R5524000: S #89 Spice, the one card a deck may hold that carries "Resource" (the Resources
  // themselves are tokens).
  "Resource",
  // R3572000: the Stinkyscape+ set's (S26): the Mindustrial and Mineral cards.
  "Mindustrial",
  "Mineral",
  // R5235002: the Felinors vs Humans set's: its 82 Plagiarized reprints (FvH #116 to #197) and its two
  // Roblox-Tool Field Spells (FvH #19 and #20). "Golem" is left out: only Golem tokens carry it, the set's
  // two and since issue #5382 the earlier sets' seven.
  "Plagiarized",
  "Roblox-Tool",
  // R5382000: the cards that lose their controller the game, Wincon's mirror: FvH #82 The Last Meow, which a
  // deck may hold (S #4.4 Last Word and S+ Alnilam, its tokens, carry it too).
  "Losecon",
  // R5680001: the Miners, S #62 to #66 Miner mk1 to mk5, and the Stinkyscape++ set's six since it ships (R5677000).
  "Miner",
  // R5865100, R7758000: the Vainglorious set's since it ships (R8144000): its Items and their five kinds, its
  // Heroes and their Disciples, and its Traces.
  "Item",
  "Defense-Item",
  "Power-Item",
  "Crystal-Item",
  "Utility-Item",
  "Consumable-Item",
  "Heroic",
  "Disciple",
  "Trace",
  // R10226000: the animals and monsters, and the ships with their pieces and drones.
  "Beast",
  "Fleet",
];

/** R4596000: the Infinite Assault's tags, its eight doctrines then its Commanders' (docs/infinite-assault.md IA11). */
export const ASSAULT_TAGS: readonly Tag[] = ["Hallucination", "Overclock", "Batch", "Recursion", "Jailbreak", "Firewall", "Scraper", "Singularity", "Commander"];

/**
 * The almanac's tag chips (R630): the deck builder's, then the tags no deckable card carries: "Prime" (R1421),
 * "AI", "Other-Origins" (Classic+ #32.1 to #32.3, R1837000), "Starship" (the Dormant Starship, which only a
 * rule makes, R3038000), the Infinite Assault's eight doctrines and "Commander"
 * (R4596000: a single-player set's, which no deck holds, R1846001), "Golem" (Felinors vs Humans #100.1 and
 * #100.2, tokens both, R5235002, and the earlier sets' Golem tokens, R5382000) and "Token".
 * "Currency" and "Valor" are Jlore Jlards' own (§8.20), which no deck holds. Every tag a catalog card carries.
 */
export const ALMANAC_TAGS: readonly Tag[] = [...FILTER_TAGS, "Prime", "AI", "Other-Origins", "Starship", ...ASSAULT_TAGS, "Golem", "Currency", "Valor", "Token"];

/** R1381: the tags of `order` a card of a shipped set carries (R1420), in order; Glitch lends none (R674). `shows`
 *  picks the sets that lend theirs: the almanac's are its tab's (R10561001). */
export function shippedTags(order: readonly Tag[], cards: readonly CardDef[], shows: (set: SetName) => boolean = setShips): readonly Tag[] {
  const carried = new Set<Tag>();
  for (const def of cards) {
    if (isGlitch(def.id) || !shows(def.set)) continue;
    for (const tag of def.tags) carried.add(tag);
  }
  return order.filter((tag) => carried.has(tag));
}

const BUNDLED: readonly CardDef[] = Object.values(CATALOG);

/** R1381: the deck builder's tag chips, read off the bundled catalog. */
export const DECK_CHIP_TAGS: readonly Tag[] = shippedTags(FILTER_TAGS, BUNDLED);

const almanacChipTags = (tab: CardTab): readonly Tag[] => shippedTags(ALMANAC_TAGS, BUNDLED, (set) => almanacSets(tab).includes(set));

/** R1381, R10561001: the almanac's tag chips on each tab, the tags of the cards the tab shows. */
export const ALMANAC_CHIP_TAGS: Readonly<Record<CardTab, readonly Tag[]>> = {
  cards: almanacChipTags("cards"),
  jlards: almanacChipTags("jlards"),
  "infinite-assault": almanacChipTags("infinite-assault"),
};

/** The sets a deck may draw on (R380: one format, every set that ships, R1380), in catalog order. */
export const FILTER_SETS: readonly SetName[] = SHIPPED_SETS;

export const FILTER_RARITIES: readonly Rarity[] = ["Common", "Rare", "Epic", "Legendary", "Mythic"];

/** Issue #3734: the keyword chips of the Collection's grid, read off the bundled catalog: every kind a shipped
 *  card (never a Token, never Glitch's) carries on either face, in string order. */
export const FILTER_KEYWORDS: readonly KeywordKind[] = shippedKeywords(BUNDLED);

function shippedKeywords(cards: readonly CardDef[]): readonly KeywordKind[] {
  const carried = new Set<KeywordKind>();
  for (const def of cards) {
    if (def.token || def.tags.includes("Token") || isGlitch(def.id) || !setShips(def.set)) continue;
    for (const kind of keywordKindsOf(def)) carried.add(kind);
  }
  return [...carried].sort();
}

export type PoolFilter = {
  sets: ReadonlySet<SetName>;
  excludedSets: ReadonlySet<SetName>;
  /** R10929000: a card with no class (a token, a mode's own) is in none, Neutral included. */
  classes: ReadonlySet<CardClass>;
  excludedClasses: ReadonlySet<CardClass>;
  costs: ReadonlySet<CostBucket>;
  excludedCosts: ReadonlySet<CostBucket>;
  types: ReadonlySet<CardType>;
  excludedTypes: ReadonlySet<CardType>;
  tags: ReadonlySet<Tag>;
  excludedTags: ReadonlySet<Tag>;
  keywords: ReadonlySet<KeywordKind>;
  excludedKeywords: ReadonlySet<KeywordKind>;
  rarities: ReadonlySet<Rarity>;
  excludedRarities: ReadonlySet<Rarity>;
  search: string;
  ownedOnly: boolean;
};

/** A filter chip's three states (R5528000): off, keeping what it names, or hiding what it names. */
export type ChipState = "off" | "include" | "exclude";

export const DEFAULT_FILTER: PoolFilter = {
  sets: new Set<SetName>(),
  excludedSets: new Set<SetName>(),
  classes: new Set<CardClass>(),
  excludedClasses: new Set<CardClass>(),
  costs: new Set<CostBucket>(),
  excludedCosts: new Set<CostBucket>(),
  types: new Set<CardType>(),
  excludedTypes: new Set<CardType>(),
  tags: new Set<Tag>(),
  excludedTags: new Set<Tag>(),
  keywords: new Set<KeywordKind>(),
  excludedKeywords: new Set<KeywordKind>(),
  rarities: new Set<Rarity>(),
  excludedRarities: new Set<Rarity>(),
  search: "",
  ownedOnly: true,
};

/** Issue #3734: "set" files a card under its set, in the order the sets ship (`SHIPPED_SETS`), the almanac's
 *  other tabs' after them (`ALMANAC_SETS`), and "newest" the card the latest patch added first. */
export type SortKey = "cost" | "name" | "rarity" | "attack" | "health" | "type" | "winRate" | "set" | "newest";

export const SORT_KEYS: readonly SortKey[] = ["cost", "name", "rarity", "attack", "health", "type", "winRate", "set", "newest"];

/** Issue #3734: the Collection's third ownership view over its one grid. */
export type Ownership = "all" | "owned" | "missing";

export const OWNERSHIPS: readonly Ownership[] = ["all", "owned", "missing"];

export type CardWinRateInfo = { winRate: number | null; hasEnoughGames: boolean };

export type PoolSort = { key: SortKey; dir: "asc" | "desc" };

export const DEFAULT_SORT: PoolSort = { key: "cost", dir: "asc" };

/** Token sorts last (only the almanac shows one). */
const RARITY_ORDER: readonly Rarity[] = ["Common", "Rare", "Epic", "Legendary", "Mythic", "Token"];

const TYPE_ORDER: readonly CardType[] = ["Unit", "Spell", "Field Spell", "Trap", "Field Trap"];

/** The printed price a card is filed under and printed with: an embiggen card's base price (§5.1), or "X". */
export function printedPrice(cost: CardCost): number | "X" {
  if (typeof cost === "number") return cost;
  if (cost === "X") return "X";
  return cost.base;
}

export function costBucket(cost: CardCost): CostBucket {
  const price = printedPrice(cost);
  if (price === "X") return "X";
  if (price >= CURVE_TOP) return "6+";
  // COST_BUCKETS opens with "0".."5", so a price below CURVE_TOP is its own position.
  return COST_BUCKETS[Math.floor(price)] ?? "0";
}

/** The number a cost sorts by: n; an embiggen card's base; X after every number. */
export function costOrder(cost: CardCost): number {
  const price = printedPrice(cost);
  return price === "X" ? Number.POSITIVE_INFINITY : price;
}

/** The deck tile's gem: the printed price, an embiggen card's base price, X as X, and nothing for no cost. */
export function tileCost(cost: CardCost | undefined): string {
  return cost === undefined ? "" : String(printedPrice(cost));
}

/** R711000: a card's words as a reader with a card table reads them (`terms` is `readerTerms()`; none for English). */
export function readerWords(def: CardDef, terms: ReaderTerms | undefined): string[] {
  if (terms === undefined) return [];
  const read = readerDef(def);
  return [
    readerName(def),
    terms.types[def.type],
    ...def.tags.map((tag) => terms.tags[tag]),
    terms.rarities[def.rarity],
    fillParams(read, "base"),
    fillParams(read, "radiant"),
    ...keywordKindsOf(def).map((kind) => terms.keywords[kind]),
  ].filter((word) => word !== undefined);
}

function keywordKindsOf(def: CardDef): KeywordKind[] {
  return [...def.base.keywords, ...def.radiant.keywords].map((keyword) => keyword.kind);
}

/** #8947: each definition's search text, and the reader's terms it was built with. A definition is never changed
 *  in place, so only the reader's language and card tables can date the text. */
const haystacks = new WeakMap<CardDef, { terms: ReaderTerms | undefined; text: string }>();

/** Everything a search term may match, folded by `foldForSearch` (issue #5769). Fields are newline-separated,
 *  and a term never holds whitespace, so no term can match across two fields. Kept per card, and built again
 *  when `readerTerms()` answers otherwise: after a language switch, or once the tables arrive (R711000). */
function haystackOf(def: CardDef): string {
  const terms = readerTerms();
  const kept = haystacks.get(def);
  if (kept !== undefined && kept.terms === terms) return kept.text;
  const text = foldForSearch(
    [
      def.name,
      def.type,
      ...def.tags,
      def.rarity,
      // Each face as it prints, its `{key}` numbers filled in (B3.4 rule 5).
      fillParams(def, "base"),
      fillParams(def, "radiant"),
      ...keywordKindsOf(def),
      ...readerWords(def, terms),
    ].join("\n"),
  );
  haystacks.set(def, { terms, text });
  return text;
}

/** Issue #4203: the stat term's grammar lives in the client's own constants (CLAUDE.md rule 9):
 *  a side is a number with an optional bound marker, joined by the separator. */
const STAT_SEPARATOR = "/";
const STAT_OR_MORE = "+";
const STAT_OR_LESS = "-";

const STAT_TERM = new RegExp(
  `^(\\d+)(\\${STAT_OR_MORE}|\\${STAT_OR_LESS})?\\${STAT_SEPARATOR}(\\d+)(\\${STAT_OR_MORE}|\\${STAT_OR_LESS})?$`,
);

type StatBound = "exact" | "atLeast" | "atMost";

function boundOf(marker: string | undefined): StatBound {
  if (marker === STAT_OR_MORE) return "atLeast";
  if (marker === STAT_OR_LESS) return "atMost";
  return "exact";
}

function meetsBound(stat: number, value: number, bound: StatBound): boolean {
  if (bound === "atLeast") return stat >= value;
  if (bound === "atMost") return stat <= value;
  return stat === value;
}

/**
 * Issue #4203: a stat term (`3/4`, `3+/4-`) tests the base face's printed stats (the numbers
 * `statOf` sorts by). Returns `null` when `term` is no stat term, so the caller falls back to
 * the text match. A card with no stats never matches, not even a bound like `0+/5+`.
 */
function statTermMatches(def: CardDef, term: string): boolean | null {
  const match = STAT_TERM.exec(term);
  if (match === null) return null;
  const attack = def.base.attack;
  const health = def.base.health;
  if (attack === undefined || health === undefined) return false;
  return (
    meetsBound(attack, Number.parseInt(match[1] ?? "", 10), boundOf(match[2])) &&
    meetsBound(health, Number.parseInt(match[3] ?? "", 10), boundOf(match[4]))
  );
}

/** A search's terms, folded as the text they are looked for in. A filter pass takes them once. */
export function searchTerms(query: string): readonly string[] {
  return foldForSearch(query)
    .trim()
    .split(/\s+/)
    .filter((term) => term.length > 0);
}

/**
 * Every term has to occur, however its case, accents and apostrophes are typed (`foldForSearch`, issue
 * #5769), in the card's name, type, tags, rarity, either face's text or keywords, or, for a reader of
 * Chinese, in the Chinese card tables (R711000).
 * A stat term (issue #4203) matches the base face's stats instead, and never the text.
 */
export function searchMatches(def: CardDef, query: string): boolean {
  return termsMatch(def, searchTerms(query));
}

function termsMatch(def: CardDef, terms: readonly string[]): boolean {
  if (terms.length === 0) return true;
  const haystack = haystackOf(def);
  return terms.every((term) => {
    const stat = statTermMatches(def, term);
    return stat === null ? haystack.includes(term) : stat;
  });
}

/**
 * Chips OR within a group and AND across groups, and an empty group is no constraint. An excluded
 * chip hides every card that matches it in its group, whatever the group's includes say (R5528000):
 * a card carrying one excluded tag or keyword among others is hidden. Ownership is `visiblePool`'s
 * job, not this function's. `terms` is `searchTerms(filter.search)`, for a caller that filters many cards.
 */
export function matchesFilter(def: CardDef, filter: PoolFilter, terms: readonly string[] = searchTerms(filter.search)): boolean {
  if (filter.classes.size > 0 || filter.excludedClasses.size > 0) {
    const cardClass = classOf(def.id);
    if (cardClass !== null && filter.excludedClasses.has(cardClass)) return false;
    if (filter.classes.size > 0 && (cardClass === null || !filter.classes.has(cardClass))) return false;
  }
  if (filter.excludedSets.has(def.set)) return false;
  if (filter.excludedCosts.has(costBucket(def.cost))) return false;
  if (filter.excludedTypes.has(def.type)) return false;
  if (def.tags.some((tag) => filter.excludedTags.has(tag))) return false;
  if (keywordKindsOf(def).some((kind) => filter.excludedKeywords.has(kind))) return false;
  if (filter.excludedRarities.has(def.rarity)) return false;
  if (filter.sets.size > 0 && !filter.sets.has(def.set)) return false;
  if (filter.costs.size > 0 && !filter.costs.has(costBucket(def.cost))) return false;
  if (filter.types.size > 0 && !filter.types.has(def.type)) return false;
  if (filter.tags.size > 0 && !def.tags.some((tag) => filter.tags.has(tag))) return false;
  if (filter.keywords.size > 0 && !keywordKindsOf(def).some((kind) => filter.keywords.has(kind))) return false;
  if (filter.rarities.size > 0 && !filter.rarities.has(def.rarity)) return false;
  return termsMatch(def, terms);
}

/** Never subtraction: `Infinity - Infinity` is NaN, and X costs are Infinity. */
function compareNumbers(left: number, right: number): number {
  if (left < right) return -1;
  if (left > right) return 1;
  return 0;
}

/** R711000: `names` is `nameCollator`'s, taken once per sort (#8947). */
function compareNames(left: CardDef, right: CardDef, names: Intl.Collator): number {
  return names.compare(readerName(left), readerName(right));
}

/** Issue #3734: the position of the patch of `PATCH_LOG` that added each card, so a later patch is a larger number;
 *  a card no patch added is -1 (it sorts after every card one did). */
const ADDED_AT: ReadonlyMap<string, number> = new Map(
  PATCH_LOG.flatMap((patch, at) => patch.changes.filter((change) => change.kind === "added").map((change) => [change.id, at] as const)),
);

function addedAt(def: CardDef): number {
  return ADDED_AT.get(def.id) ?? -1;
}

function comparePrimary(
  key: "cost" | "name" | "rarity" | "type" | "set" | "newest",
  left: CardDef,
  right: CardDef,
  names: Intl.Collator,
): number {
  switch (key) {
    case "set":
      return compareNumbers(ALMANAC_SETS.indexOf(left.set), ALMANAC_SETS.indexOf(right.set));
    case "newest":
      // Ascending is newest first: the later patch is the smaller key.
      return compareNumbers(addedAt(right), addedAt(left));
    case "cost":
      return compareNumbers(costOrder(left.cost), costOrder(right.cost));
    case "name":
      return compareNames(left, right, names);
    case "rarity":
      return compareNumbers(RARITY_ORDER.indexOf(left.rarity), RARITY_ORDER.indexOf(right.rarity));
    case "type":
      return compareNumbers(TYPE_ORDER.indexOf(left.type), TYPE_ORDER.indexOf(right.type));
  }
}

/** Ties, always ascending whatever `dir` says: cost, then name, then the numeric catalog index. */
function compareTies(left: CardDef, right: CardDef, names: Intl.Collator): number {
  const byCost = compareNumbers(costOrder(left.cost), costOrder(right.cost));
  if (byCost !== 0) return byCost;
  const byName = compareNames(left, right, names);
  if (byName !== 0) return byName;
  // §5: `index` is "43" or "51.1", so it compares as a number.
  return compareNumbers(Number.parseFloat(left.index), Number.parseFloat(right.index));
}

function statOf(def: CardDef, key: "attack" | "health"): number | undefined {
  return key === "attack" ? def.base.attack : def.base.health;
}

/** `dir` flips only the primary key. For attack and health, a card with no stats goes last in both directions. */
export function sortPool(
  ids: readonly string[],
  catalog: CatalogSnapshot,
  sort: PoolSort,
  winRates?: ReadonlyMap<string, CardWinRateInfo>,
  locale: Locale = getLocale(),
): string[] {
  const flip = sort.dir === "desc" ? -1 : 1;
  const names = nameCollator(locale);
  return [...ids].sort((leftId, rightId) => {
    const left = catalog.cards[leftId];
    const right = catalog.cards[rightId];
    // `visiblePool` hands this only ids the catalog knows.
    if (left === undefined || right === undefined) return 0;

    if (sort.key === "winRate") {
      const leftRate = winRates?.get(leftId);
      const rightRate = winRates?.get(rightId);
      const leftQualifies = leftRate !== undefined && leftRate.hasEnoughGames && leftRate.winRate !== null;
      const rightQualifies = rightRate !== undefined && rightRate.hasEnoughGames && rightRate.winRate !== null;
      if (leftQualifies && !rightQualifies) return -1;
      if (!leftQualifies && rightQualifies) return 1;
      if (leftQualifies && rightQualifies && leftRate.winRate !== null && rightRate.winRate !== null) {
        const byRate = compareNumbers(leftRate.winRate, rightRate.winRate) * flip;
        if (byRate !== 0) return byRate;
      }
      return compareTies(left, right, names);
    }

    if (sort.key === "attack" || sort.key === "health") {
      const leftStat = statOf(left, sort.key);
      const rightStat = statOf(right, sort.key);
      if (leftStat === undefined && rightStat !== undefined) return 1;
      if (leftStat !== undefined && rightStat === undefined) return -1;
      if (leftStat !== undefined && rightStat !== undefined) {
        const byStat = compareNumbers(leftStat, rightStat) * flip;
        if (byStat !== 0) return byStat;
      }
      return compareTies(left, right, names);
    }

    const primary = comparePrimary(sort.key, left, right, names) * flip;
    if (primary !== 0) return primary;
    return compareTies(left, right, names);
  });
}

/**
 * What the pool grid shows: `poolFrom(catalog, filter.ownedOnly ? collection : null)` (so Tokens
 * never appear, and unchecking "owned" shows every other catalog card), filtered, then sorted.
 */
export function visiblePool(
  catalog: CatalogSnapshot,
  collection: Collection | null,
  filter: PoolFilter,
  sort: PoolSort,
  winRates?: ReadonlyMap<string, CardWinRateInfo>,
  locale: Locale = getLocale(),
): readonly string[] {
  return filteredAndSorted(poolFrom(catalog, filter.ownedOnly ? collection : null), catalog, filter, sort, winRates, locale);
}

/** R10561001, R10929000: `filter` with the set, tag and class chips a tab does not offer turned off, so none it cannot show empties the
 *  grid. */
export function keepOffered(
  filter: PoolFilter,
  sets: readonly SetName[],
  tags: readonly Tag[],
  classes: readonly CardClass[] = CARD_CLASSES,
): PoolFilter {
  const kept = <T>(chosen: ReadonlySet<T>, offered: readonly T[]): ReadonlySet<T> => new Set(offered.filter((item) => chosen.has(item)));
  return {
    ...filter,
    sets: kept(filter.sets, sets),
    excludedSets: kept(filter.excludedSets, sets),
    tags: kept(filter.tags, tags),
    excludedTags: kept(filter.excludedTags, tags),
    classes: kept(filter.classes, classes),
    excludedClasses: kept(filter.excludedClasses, classes),
  };
}

/**
 * What the almanac's grid shows on a tab (R630, R10561001): every card of the tab's sets, tokens included, but Glitch
 * (R674), filtered, then sorted. There is no collection, so `filter.ownedOnly` is not read.
 */
export function almanacPool(
  catalog: CatalogSnapshot,
  filter: PoolFilter,
  sort: PoolSort,
  winRates?: ReadonlyMap<string, CardWinRateInfo>,
  locale: Locale = getLocale(),
  tab: CardTab = "cards",
): readonly string[] {
  return filteredAndSorted(almanacShelf(catalog.cards, tab), catalog, filter, sort, winRates, locale);
}

/**
 * Issue #3734: what the Collection's grid shows: every card of `shelf`, filtered and sorted, then narrowed to the
 * ones `owned` holds ("owned"), the ones it does not ("missing") or both ("all"). The caller's `shelf` already
 * leaves a Token or Glitch out, and `filter.ownedOnly` is never read: ownership is its own control here.
 */
export function collectionPool(
  shelf: readonly string[],
  catalog: CatalogSnapshot,
  owned: ReadonlySet<string>,
  ownership: Ownership,
  filter: PoolFilter,
  sort: PoolSort,
  locale: Locale = getLocale(),
): readonly string[] {
  const ids = filteredAndSorted(shelf, catalog, filter, sort, undefined, locale);
  if (ownership === "all") return ids;
  return ids.filter((id) => owned.has(id) === (ownership === "owned"));
}

function filteredAndSorted(
  shelf: readonly string[],
  catalog: CatalogSnapshot,
  filter: PoolFilter,
  sort: PoolSort,
  winRates?: ReadonlyMap<string, CardWinRateInfo>,
  locale: Locale = getLocale(),
): readonly string[] {
  const terms = searchTerms(filter.search);
  const kept = shelf.filter((id) => {
    const def = catalog.cards[id];
    return def !== undefined && matchesFilter(def, filter, terms);
  });
  return sortPool(kept, catalog, sort, winRates, locale);
}

/** Per-bucket card counts for a deck's mana curve. Ids the catalog does not know are skipped. */
export function manaCurve(
  cardIds: readonly string[],
  catalog: CatalogSnapshot,
): Readonly<Record<CostBucket, number>> {
  const counts: Record<CostBucket, number> = {
    "0": 0,
    "1": 0,
    "2": 0,
    "3": 0,
    "4": 0,
    "5": 0,
    "6+": 0,
    X: 0,
  };
  for (const id of cardIds) {
    const def = catalog.cards[id];
    if (def === undefined) continue;
    counts[costBucket(def.cost)] += 1;
  }
  return counts;
}

/** R10929000: how many of a deck's cards each class has, in `CARD_CLASSES`' order, the classes with none left out. */
export function classCounts(cardIds: readonly string[]): readonly (readonly [CardClass, number])[] {
  const counts = new Map<CardClass, number>();
  for (const id of cardIds) {
    const cardClass = classOf(id);
    if (cardClass !== null) counts.set(cardClass, (counts.get(cardClass) ?? 0) + 1);
  }
  return CARD_CLASSES.flatMap((cardClass) => {
    const count = counts.get(cardClass);
    return count === undefined ? [] : [[cardClass, count] as const];
  });
}

/**
 * The order a deck's list tiles are drawn in. Display only. What `save` sends is the draft in the
 * order the player built it, never this.
 */
export function deckListOrder(cardIds: readonly string[], catalog: CatalogSnapshot, locale: Locale = getLocale()): string[] {
  const names = nameCollator(locale);
  return [...cardIds].sort((leftId, rightId) => {
    const left = catalog.cards[leftId];
    const right = catalog.cards[rightId];
    if (left === undefined || right === undefined) {
      if (left !== undefined) return -1;
      if (right !== undefined) return 1;
      return leftId < rightId ? -1 : leftId > rightId ? 1 : 0;
    }
    const byCost = compareNumbers(costOrder(left.cost), costOrder(right.cost));
    if (byCost !== 0) return byCost;
    const byName = compareNames(left, right, names);
    if (byName !== 0) return byName;
    return leftId < rightId ? -1 : leftId > rightId ? 1 : 0;
  });
}

/** A copy of `set` with `value` added when absent and removed when present. */
export function toggled<T>(set: ReadonlySet<T>, value: T): ReadonlySet<T> {
  const next = new Set(set);
  if (next.has(value)) next.delete(value);
  else next.add(value);
  return next;
}

/** A chip's state from the group's two sets (R5528000): included wins, since a value in both hides. */
export function chipStateOf<T>(include: ReadonlySet<T>, exclude: ReadonlySet<T>, value: T): ChipState {
  if (include.has(value)) return "include";
  if (exclude.has(value)) return "exclude";
  return "off";
}

/**
 * One click of a tristate chip (R5528000): off keeps what the chip names, a keep hides it, a hide
 * turns it off. New sets both times, never a mutation.
 */
export function cycledChip<T>(
  include: ReadonlySet<T>,
  exclude: ReadonlySet<T>,
  value: T,
): { include: ReadonlySet<T>; exclude: ReadonlySet<T> } {
  if (include.has(value)) {
    const nextInclude = new Set(include);
    nextInclude.delete(value);
    return { include: nextInclude, exclude: new Set(exclude).add(value) };
  }
  if (exclude.has(value)) {
    const nextExclude = new Set(exclude);
    nextExclude.delete(value);
    return { include: new Set(include), exclude: nextExclude };
  }
  return { include: new Set(include).add(value), exclude: new Set(exclude) };
}
