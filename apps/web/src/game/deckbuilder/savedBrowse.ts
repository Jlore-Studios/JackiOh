// The deck builder's filter and sort, remembered per device (#263). One localStorage key; every
// storage access sits in try/catch, because storage can be missing, full or throw on access.
//
// What is read back is checked chip by chip against the lists `filters.ts` offers, so a saved copy
// from an older build loses only what no longer exists. When filter and sort are both back at their
// defaults the key is removed, so nothing a reload restores can hide a card the player did not ask
// to hide. The almanac (R630) browses without one and starts clean every visit.

import type { CardType, KeywordKind, Rarity, SetName, Tag } from "@jackioh/shared";

import { CARD_CLASSES, type CardClass } from "../../cards/cardClass.ts";
import {
  COST_BUCKETS,
  DEFAULT_FILTER,
  DEFAULT_SORT,
  FILTER_KEYWORDS,
  FILTER_RARITIES,
  FILTER_SETS,
  FILTER_TAGS,
  FILTER_TYPES,
  SORT_KEYS,
  type CostBucket,
  type PoolFilter,
  type PoolSort,
} from "./filters.ts";
import type { StorageLike } from "./sync.ts";
import { readStoredJson } from "../../net/storage.ts";
import { isRecord } from "../../wire/json.ts";

export const SAVED_BROWSE_KEY = "jackioh.deckbuilder.browse.v1";

export type SavedBrowse = { filter: PoolFilter; sort: PoolSort };

type Stored = {
  sets: string[];
  costs: string[];
  types: string[];
  tags: string[];
  keywords: string[];
  rarities: string[];
  /** R5528000: optional, so a copy an older build wrote still parses. */
  excludedSets?: string[];
  excludedCosts?: string[];
  excludedTypes?: string[];
  excludedTags?: string[];
  excludedKeywords?: string[];
  excludedRarities?: string[];
  /** R10929000: optional for the same reason. */
  classes?: string[];
  excludedClasses?: string[];
  search: string;
  ownedOnly: boolean;
  sort: PoolSort;
};

function pick<T extends string>(value: unknown, allowed: readonly T[]): ReadonlySet<T> {
  if (!Array.isArray(value)) return new Set<T>();
  return new Set(allowed.filter((item) => value.includes(item)));
}

function sortOf(value: unknown): PoolSort {
  if (typeof value !== "object" || value === null) return DEFAULT_SORT;
  const record = value as Record<string, unknown>;
  const key = SORT_KEYS.find((item) => item === record.key);
  const dir = record.dir === "asc" || record.dir === "desc" ? record.dir : undefined;
  if (key === undefined || dir === undefined) return DEFAULT_SORT;
  return { key, dir };
}

function defaultBrowse(): SavedBrowse {
  return { filter: DEFAULT_FILTER, sort: DEFAULT_SORT };
}

function fromStored(data: Record<string, unknown>): SavedBrowse {
  if (!isRecord(data)) return defaultBrowse();
  return {
    filter: {
      sets: pick<SetName>(data.sets, FILTER_SETS),
      excludedSets: pick<SetName>(data.excludedSets ?? [], FILTER_SETS),
      classes: pick<CardClass>(data.classes, CARD_CLASSES),
      excludedClasses: pick<CardClass>(data.excludedClasses, CARD_CLASSES),
      costs: pick<CostBucket>(data.costs, COST_BUCKETS),
      excludedCosts: pick<CostBucket>(data.excludedCosts ?? [], COST_BUCKETS),
      types: pick<CardType>(data.types, FILTER_TYPES),
      excludedTypes: pick<CardType>(data.excludedTypes ?? [], FILTER_TYPES),
      tags: pick<Tag>(data.tags, FILTER_TAGS),
      excludedTags: pick<Tag>(data.excludedTags ?? [], FILTER_TAGS),
      keywords: pick<KeywordKind>(data.keywords, FILTER_KEYWORDS),
      excludedKeywords: pick<KeywordKind>(data.excludedKeywords ?? [], FILTER_KEYWORDS),
      rarities: pick<Rarity>(data.rarities, FILTER_RARITIES),
      excludedRarities: pick<Rarity>(data.excludedRarities ?? [], FILTER_RARITIES),
      search: typeof data.search === "string" ? data.search : DEFAULT_FILTER.search,
      ownedOnly: typeof data.ownedOnly === "boolean" ? data.ownedOnly : DEFAULT_FILTER.ownedOnly,
    },
    sort: sortOf(data.sort),
  };
}

/** True when `filter` constrains nothing more than `DEFAULT_FILTER` does. */
export function isDefaultFilter(filter: PoolFilter): boolean {
  return (
    filter.sets.size === 0 &&
    filter.excludedSets.size === 0 &&
    filter.classes.size === 0 &&
    filter.excludedClasses.size === 0 &&
    filter.costs.size === 0 &&
    filter.excludedCosts.size === 0 &&
    filter.types.size === 0 &&
    filter.excludedTypes.size === 0 &&
    filter.tags.size === 0 &&
    filter.excludedTags.size === 0 &&
    filter.keywords.size === 0 &&
    filter.excludedKeywords.size === 0 &&
    filter.rarities.size === 0 &&
    filter.excludedRarities.size === 0 &&
    filter.search === DEFAULT_FILTER.search &&
    filter.ownedOnly === DEFAULT_FILTER.ownedOnly
  );
}

function isDefaultSort(sort: PoolSort): boolean {
  return sort.key === DEFAULT_SORT.key && sort.dir === DEFAULT_SORT.dir;
}

/** The saved filter and sort, or the defaults when nothing usable is saved. */
export function loadBrowse(storage: StorageLike | null): SavedBrowse {
  return readStoredJson(SAVED_BROWSE_KEY, fromStored, defaultBrowse, storage);
}

/** Saves the pair, or removes the key when both are at their defaults. A refusal is swallowed. */
export function saveBrowse(storage: StorageLike | null, browse: SavedBrowse): void {
  if (storage === null) return;
  try {
    if (isDefaultFilter(browse.filter) && isDefaultSort(browse.sort)) {
      storage.removeItem(SAVED_BROWSE_KEY);
      return;
    }
    const { filter, sort } = browse;
    const stored: Stored = {
      sets: [...filter.sets],
      costs: [...filter.costs],
      types: [...filter.types],
      tags: [...filter.tags],
      keywords: [...filter.keywords],
      rarities: [...filter.rarities],
      excludedSets: [...filter.excludedSets],
      excludedCosts: [...filter.excludedCosts],
      excludedTypes: [...filter.excludedTypes],
      excludedTags: [...filter.excludedTags],
      excludedKeywords: [...filter.excludedKeywords],
      excludedRarities: [...filter.excludedRarities],
      classes: [...filter.classes],
      excludedClasses: [...filter.excludedClasses],
      search: filter.search,
      ownedOnly: filter.ownedOnly,
      sort,
    };
    storage.setItem(SAVED_BROWSE_KEY, JSON.stringify(stored));
  } catch {
    // Storage refused: the workshop's state still holds the choice for this page.
  }
}
