// The deck workshop's `data-testid` vocabulary, in one file (SPEC §9.4, R250–R256).
//
// BUILD M5-T1 fixes the board's testids and `e2e/support/testids.ts` mirrors them; this file is the
// builder's half of that contract. One deck is open at a time, so its elements carry no number.
// `data-legal="false"` is `e2e/support/testids.ts`'s `ILLEGAL` (the board's M5-T2 highlighting): a
// pool card the open deck will not take is the same statement.

import type { CardType, Rarity, Tag } from "@jackioh/shared";
import type { LoadoutRule } from "@jackioh/validator";

import type { CardClass } from "../../cards/cardClass.ts";
import type { CostBucket } from "./filters.ts";

// The workshop

/** The workshop's root; `data-view="list|editor"` says which half a phone shows. */
export const WORKSHOP = "workshop";

/** The save status line, always on screen: `data-state="saved|saving|offline|error|stale"` (R256, #7340). */
export const SYNC_STATUS = "sync-status";

/**
 * #7340: the stale-catalog banner, shown while the server's catalog is newer than this workshop's
 * build, and the reload behind it. Saves stop until the reload; edits stay on this device.
 */
export const STALE_CATALOG_BANNER = "stale-catalog-banner";
export const STALE_CATALOG_RELOAD = "stale-catalog-reload";

export const WORKSHOP_BACK = "workshop-back";

export const WORKSHOP_EMPTY = "workshop-empty";

export const DECK_LIST = "deck-list";
export const DECK_CAP = "deck-cap";
/** R3228000: the rail's empty state when no deck is kept, and its New deck action. */
export const DECK_LIST_EMPTY = "deck-list-empty";
export const DECK_LIST_EMPTY_NEW = "deck-list-empty-new";

/**
 * One saved deck in the list: `data-count` (its cards), `data-status` (`ready`, `complete`,
 * `incomplete`, `unowned` or `invalid`, the chip it wears), `data-unsynced="true"` while a save is
 * pending, and `aria-current="true"` when it is open.
 */
export function deckRowId(deckId: string): string {
  return `deck-row-${deckId}`;
}

/**
 * R2097000's badge, on a deck's row (beside its button, never inside it) and in its editor;
 * `data-deck`, `data-count`, `data-version`, `aria-expanded`.
 */
export const DECK_PATCH_BADGE = "deck-patch-badge";

export const DECK_PATCH_CARDS = "deck-patch-cards";

/** R2097000: the notice that the newest patch's changes didn't load (`role=alert`), on a row or in the editor; `data-deck`. */
export const DECK_PATCH_ERROR = "deck-patch-error";

/** Its Try again button; `data-deck`. */
export const DECK_PATCH_RETRY = "deck-patch-retry";

/** R2097000: one card the newest patch changed of a deck, `data-card` its id. */
export function deckPatchCardId(cardId: string): string {
  return `deck-patch-card-${cardId}`;
}

export const DECK_NEW = "deck-new";
export const DECK_CAP_REASON = "deck-cap-reason";

export const TRIO_LIST = "trio-list";
export const TRIO_CAP = "trio-cap";
export const TRIO_NEW = "trio-new";
export const TRIO_CAP_REASON = "trio-cap-reason";

/** One saved trio in the list: `data-ready="true|false"` (R253's Conquest verdict). */
export function trioRowId(trioId: string): string {
  return `trio-row-${trioId}`;
}

// The deck editor

export const DECK_EDITOR = "deck-editor";

/** The open deck's name (D1 met gently: an emptied name saves as "Untitled deck"). */
export const DECK_NAME_INPUT = "deck-name-input";

export const DECK_COUNT = "deck-count";

export const DECK_DROP = "deck-drop";

export const DECK_CARDS = "deck-cards";

/**
 * One card in the open deck: a tile whose click takes it out. `data-conflict="true"` and
 * `data-conflict-with="<deck name>"` when a compared deck holds it too (shown, never removed).
 */
export function deckCardId(cardId: string): string {
  return `deck-card-${cardId}`;
}

export const DECK_CURVE = "deck-curve";

/** R10929000: the deck's count by class, one `data-class`, `data-count` entry a class it holds. */
export const DECK_CLASSES = "deck-classes";

export const DECK_FOLD = "deck-fold";

export const DECK_STATUS = "deck-status";

/** The server's refusal of this deck's last save, verbatim (R256). */
export const DECK_SAVE_ERROR = "deck-save-error";

/** Copies the deck's code (R255), and shows it in `deck-code-output`, a read-only field. */
export const DECK_COPY_CODE = "deck-copy-code";
export const DECK_CODE_OUTPUT = "deck-code-output";

/** R2119000: deletes the deck at once, behind the undo toast (`undo/UndoToast.tsx`). */
export const DECK_DELETE = "deck-delete";

/**
 * #2096: Duplicate in the open deck's actions, and the reason it gives when off at the deck limit.
 * Each row in the list has its own, `deck-duplicate-<deckId>` (never `deck-row-…`, which the e2e
 * specs read as the rows).
 */
export const DECK_DUPLICATE = "deck-duplicate";
export const DECK_DUPLICATE_REASON = "deck-duplicate-reason";

export function deckDuplicateId(deckId: string): string {
  return `deck-duplicate-${deckId}`;
}

/** #1991: "Practice with this deck", on a complete deck while the workshop is saved. */
export const DECK_TO_PRACTICE = "deck-to-practice";

/**
 * "Compare with" (R251): a select whose options are `trio:<trioId>` (a trio this deck is in: its
 * other decks), `deck:<deckId>` (another deck, up to two at once) and `none`. Each compared deck is
 * then a chip, `deck-compare-<deckId>`, whose press stops comparing with it.
 */
export const DECK_COMPARE_SELECT = "deck-compare-select";

/**
 * R1297000: the open deck's playmat, backdrop and card back live behind this top-bar button, so the
 * sidebar keeps the verdict and the pool's first row on the first screen (BUILD M5-T1).
 */
export const DECK_COSMETICS_BUTTON = "deck-cosmetics-button";

/**
 * R2100000: the open deck's History, a button in the editor's head after the name, and its panel:
 * one `deck-history-row` per kept version, newest first (`data-version`), each but the newest with
 * its Restore, `deck-history-restore-<versionId>`.
 */
export const DECK_HISTORY_BUTTON = "deck-history-button";
export const DECK_HISTORY_PANEL = "deck-history-panel";
export const DECK_HISTORY_ROW = "deck-history-row";

export function deckHistoryRestoreId(versionId: string): string {
  return `deck-history-restore-${versionId}`;
}

/** R2100000: the history panel's Try again, beside its failed versions read. */
export const DECK_HISTORY_RETRY = "deck-history-retry";

/** #2099: the open deck's Undo and Redo, in the top bar; each is off with nothing to move. */
export const DECK_UNDO = "deck-undo";
export const DECK_REDO = "deck-redo";

export function deckCompareChipId(deckId: string): string {
  return `deck-compare-${deckId}`;
}

export const DECK_CONFLICTS = "deck-conflicts";

export const DECK_VERDICT = "deck-verdict";

/** The list every L1–L6 sentence is rendered into, in a deck's verdict and in a trio's. */
export const LOADOUT_ERRORS = "loadout-errors";

/**
 * One marker per failure, carrying the validator's sentence and nothing else. Several elements
 * may share a testid (the validator reports every failure), which is why each also carries
 * `data-rule` and, where the validator named them, `data-deck` and `data-card`.
 */
export function loadoutErrorId(rule: LoadoutRule): string {
  return `loadout-error-${rule}`;
}

export const DECKBUILDER_LOADING = "deckbuilder-loading";

export const DECKBUILDER_ERROR = "deckbuilder-error";

/** The decks read's Try again, beside `DECKBUILDER_ERROR` (#1485). */
export const DECKBUILDER_RETRY = "deckbuilder-retry";

/** Issue #3734: the card ghost that follows a pointer while a pool card is dragged to the deck (`DeckDrag.tsx`). */
export const DECK_DRAG_GHOST = "deck-drag-ghost";

// The trio editor

export const TRIO_EDITOR = "trio-editor";

/** The open trio's name (T1 met gently: an emptied name saves as "Untitled trio"). */
export const TRIO_NAME_INPUT = "trio-name-input";

/** Surfacing of the L4 shared-card rule before queue (SPEC §9.4, R250). */
export const TRIO_L4_HINT = "trio-l4-hint";

export function trioSlotId(slot: number): string {
  return `trio-slot-${String(slot)}`;
}

export function trioOpenDeckId(slot: number): string {
  return `trio-open-${String(slot)}`;
}

/** R253's Conquest verdict (`data-ready`): "Ready for Conquest", or `loadout-errors`. */
export const TRIO_VERDICT = "trio-verdict";

export const TRIO_COMPARE = "trio-compare";

/**
 * Card `cardId` in slot `n`'s column (1-based): `data-conflict="true|false"`, and, for a card
 * another slot's deck holds too, `data-conflict-with="<deck name>"` (names joined with ", ").
 */
export function trioCardId(slot: number, cardId: string): string {
  return `trio-card-${String(slot)}-${cardId}`;
}

/** R2119000: as `DECK_DELETE`, for the trio. */
export const TRIO_DELETE = "trio-delete";

/** R339: "Copy trio code", and the read-only field the code is shown in once copied. */
export const TRIO_COPY_CODE = "trio-copy-code";
export const TRIO_CODE_OUTPUT = "trio-code-output";

// Import (R255)

export const DECK_IMPORT_OPEN = "deck-import-open";

export const DECK_IMPORT = "deck-import";

export const DECK_IMPORT_INPUT = "deck-import-input";

/**
 * The live read of the pasted code, `data-ok="true|false"`: the name, the count, what was left
 * out and which cards are not owned, or the reason the code cannot be read.
 */
export const DECK_IMPORT_PREVIEW = "deck-import-preview";

/** "Import as new deck": off until the code reads, and at the deck cap (`deck-import-cap-reason`
 *  says why). */
export const DECK_IMPORT_SUBMIT = "deck-import-submit";
export const DECK_IMPORT_CAP_REASON = "deck-import-cap-reason";
export const DECK_IMPORT_CANCEL = "deck-import-cancel";

// Import a trio (R339–R341)

export const TRIO_IMPORT_OPEN = "trio-import-open";

export const TRIO_IMPORT = "trio-import";

export const TRIO_IMPORT_INPUT = "trio-import-input";

/**
 * The live read of the pasted trio code, `data-ok="true|false"`: the trio's name, each slot's deck
 * (`trio-import-slot-<n>`), the cards the decks share (`trio-import-shared`), or the reason the
 * code cannot be read.
 */
export const TRIO_IMPORT_PREVIEW = "trio-import-preview";

export function trioImportSlotId(slot: number): string {
  return `trio-import-slot-${String(slot)}`;
}

export const TRIO_IMPORT_SHARED = "trio-import-shared";

/**
 * "Import as new trio": off until the code reads, and while the caps leave too little room, with
 * `trio-import-cap-reason` saying exactly how many deck and trio slots it needs (R340;
 * `data-decks-short`, `data-trios-short`).
 */
export const TRIO_IMPORT_SUBMIT = "trio-import-submit";
export const TRIO_IMPORT_CAP_REASON = "trio-import-cap-reason";
export const TRIO_IMPORT_CANCEL = "trio-import-cancel";

export const TRIO_IMPORT_ERROR = "trio-import-error";

// Browse: filters, sort, the pool grid and its inspect control (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface D).
// `e2e/support/testids.ts` block A14 mirrors these name for name.
// No new name starts with `card-` or `hand-card-`: `cy.fieldCardByName` and `cy.handCardByName`
// select on those prefixes, and a new id carrying one would hijack them.

// R3572000: a Greek letter reads as its name, so the Automa-α to Automa-ζ and Automa-Ω chips each get an id.
/** `value` without its leading and trailing hyphens (#4009: `/^-+|-+$/` scans super-linearly). */
function stripEdgeHyphens(value: string): string {
  let start = 0;
  while (value.charAt(start) === "-") start++;
  let end = value.length;
  while (end > start && value.charAt(end - 1) === "-") end--;
  return value.slice(start, end);
}

export function slugOf(value: string): string {
  return stripEdgeHyphens(
    value
      .toLowerCase()
      .replace(/α/g, "alpha")
      .replace(/β/g, "beta")
      .replace(/γ/g, "gamma")
      .replace(/δ/g, "delta")
      .replace(/ζ/g, "zeta")
      .replace(/ω/g, "omega")
      .replace(/[^a-z0-9]+/g, "-"),
  );
}

export const DB_FILTERS = "db-filters";

export const DB_SEARCH = "db-search";

export function filterCostId(bucket: CostBucket): string {
  return `db-filter-cost-${bucket}`;
}

export function filterClassId(cardClass: CardClass): string {
  return `db-filter-class-${slugOf(cardClass)}`;
}

export function filterTypeId(type: CardType): string {
  return `db-filter-type-${slugOf(type)}`;
}

export function filterTagId(tag: Tag): string {
  return `db-filter-tag-${slugOf(tag)}`;
}

export function filterSetId(set: string): string {
  return `db-filter-set-${slugOf(set.replace(/\+/g, " plus"))}`;
}

export function filterRarityId(rarity: Rarity): string {
  return `db-filter-rarity-${slugOf(rarity)}`;
}

/** Issue #3734: a keyword chip of the Collection's filters. */
export function filterKeywordId(kind: string): string {
  return `db-filter-keyword-${slugOf(kind)}`;
}

/** Issue #3734: an ownership chip of the Collection's filters: all, owned or missing. */
export function filterOwnershipId(view: "all" | "owned" | "missing"): string {
  return `db-filter-ownership-${view}`;
}

export const DB_FILTER_OWNED = "db-filter-owned";

/** Issue #7211: why the Owned only box is off when the collection could not be read. */
export const DB_FILTER_OWNED_REASON = "db-filter-owned-reason";

export const DB_FILTER_CLEAR = "db-filter-clear";
export const DB_FILTER_TOGGLE = "db-filter-toggle";

export const DB_SORT = "db-sort";

export const DB_SORT_DIR = "db-sort-dir";

export const DB_RESULT_COUNT = "db-result-count";

export const DB_EMPTY = "db-empty";

/** The win-rate sort's notice over the pool, `data-state="loading|failed"` (useCardWinRates.ts). */
export const DB_WINRATE_NOTICE = "db-winrate-notice";

export const DB_WINRATE_RETRY = "db-winrate-retry";

/** The card pool, and one entry per card in it: `card-pool-<id>` carries `data-legal`,
 *  `data-in-deck="true"` when the open deck holds it, and `data-unavailable="true"` with
 *  `data-held-by="<deck name>"` when a compared deck does (R251). */
export const CARD_POOL = "card-pool";

export function poolCardId(cardId: string): string {
  return `${CARD_POOL}-${cardId}`;
}

export function addPoolId(cardId: string): string {
  return `db-add-${cardId}`;
}

/** R6124000: the win-rate badge a pool card wears while the pool is sorted by Win %. */
export function poolRateId(cardId: string): string {
  return `db-rate-${cardId}`;
}

/**
 * R3734001 (issue #3734): the pool cards the deck editor's drag lifts. This is a full CSS
 * selector, not a `data-testid` value: `DeckDrag.tsx` passes it to `closest` bare, and specs
 * `.find()` it bare inside `ts(CARD_POOL)` — never wrap it in `ts()`. The read-only Almanac's
 * cards (R630) carry no `data-legal`, so none of them match (CLAUDE.md rule 15: the check moves
 * with the rename).
 */
export const DECK_DRAG_CARD = ".db-card[data-legal]";

export const DB_DETAIL_ADD = "db-detail-add";

export const DB_SIDEBAR = "db-sidebar";

