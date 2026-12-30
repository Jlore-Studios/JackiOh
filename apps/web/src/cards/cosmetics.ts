// R1295000: the card cosmetics a player's own cards wear: a foil over the art, a finish on the print and a
// border round the frame. R1953001: nothing sets the account-wide picks of those three
// (`COSMETICS_SETTINGS_KEY`, the account's `cosmetics` group, R633) and no face wears them; the group keeps
// its shape (R1655000). R1297000: the same store holds the deck slots, the playmat (`table`), the backdrop
// (`field`) and the card back (`cardBack`). Ids are the registry's (`crates/shared/cosmetics.json`, generated
// into `wire/generated/cosmetics.ts`); an unknown id (a newer client's) is kept, never overwritten, and drawn
// as its kind's default. The picks never reach the engine, an action, `PlayerView` or the log; a face wears
// them only where the board says it is the viewer's own card in a game (`worn`, game/wearer.ts). An opponent's
// side, and every side of a watched or replayed online game, wears its seat's loadout frozen at match start
// (R1834002, `cards/loadouts.ts`); every other face draws the defaults (CLAUDE.md rule 7). Each slot is its
// own face attribute, apart from the rarity foil (`data-foil`, model.ts), so a decorative foil never blurs
// Mythic and Radiant. R1834000: a card's picks live on the account, this store is the device's cache
// (`cardPicksSync.ts`, `subscribeCardPickWrites`); it keeps what it is given, and the wear path and
// `useCanEquip` apply ownership. A Mythic face wearing its rarity foil (R2721000) wears no cosmetic
// foil, and a Radiant face no foil, finish or border.
// R3335000: the store also holds the four Starship picks (`STARSHIP_SLOT_KINDS`), which a launched Starship wears by
// the same rule (`useStarshipLook`). R3335002: a Fleet track reward or a Jlorious one is earned only (`earnedOnly`).

import {
  createContext,
  createElement,
  useCallback,
  useContext,
  useSyncExternalStore,
  type ReactElement,
  type ReactNode,
} from "react";

import { COSMETIC_ID_MAX_LENGTH, COSMETIC_KINDS, COSMETICS } from "../wire/generated/cosmetics.ts";
import { useFxSettings } from "../fx/settings.ts";
import { useOsReducedMotion } from "../game/useOsReducedMotion.ts";
import {
  REST_RANK,
  resetMotionSlotsForTests,
  useLoopSlot,
  useMotionSlot,
  usePageVisible,
  type LoopRank,
  type SlotRank,
} from "./motionSlots.ts";
import { useSetting } from "../settings/store.ts";
import type { SeatLoadout } from "./loadouts.ts";
import type { StarshipLook } from "./art/starshipLooks.ts";
import { foilFor } from "./frame.ts";
import { identityOf } from "./fused.ts";
import { pickIdOf } from "./lookOf.ts";
import type { FaceModel } from "./model.ts";
import { CARD_SETTINGS_DEFAULTS, useCardSettings } from "./settings.ts";
import { localStorageOrNull, readStoredJson, setStored } from "../net/storage.ts";
import { ANIMATED_ART_ID_PREFIX, AUGMENT_ID_PREFIX, FULL_ART_ID_PREFIX, VERSION_ID_PREFIX, isOfferedId, offeredOn } from "./versions.ts";

export { ANIMATED_ART_ID_PREFIX };
export type { StarshipLook };

export type CosmeticKind = (typeof COSMETIC_KINDS)[number];
/** R1297000: the kinds a card wears, and the kinds a deck carries (the registry's order). */
export const CARD_SLOT_KINDS = ["foil", "finish", "border"] as const satisfies readonly CosmeticKind[];
export const DECK_SLOT_KINDS = ["table", "field", "cardBack"] as const satisfies readonly CosmeticKind[];
/** R3335000: the kinds that dress every Starship the account launches, account-wide (the registry's order). */
export const STARSHIP_SLOT_KINDS = ["starshipHull", "starshipLivery", "starshipTrail", "starshipPieceSkin"] as const satisfies readonly CosmeticKind[];
export type CardSlotKind = (typeof CARD_SLOT_KINDS)[number];
export type DeckSlotKind = (typeof DECK_SLOT_KINDS)[number];
export type StarshipSlotKind = (typeof STARSHIP_SLOT_KINDS)[number];
export type Cosmetic = (typeof COSMETICS)[number];
export type CosmeticId = Cosmetic["id"];
/** A pick per kind. A stored pick is any short text, an id this client may not know among them. */
export type CardCosmetics = Record<CosmeticKind, string> & {
  /** R10040000: the account's favorite hero, a portrait's registry id. Absent, the account has picked none. */
  portrait?: string;
};

export const COSMETICS_SETTINGS_KEY = "jackioh.cosmetics.v1";

/** The kind's entries, in the registry's order: its default first. */
export function cosmeticsOf(kind: Cosmetic["kind"]): readonly Cosmetic[] {
  return COSMETICS.filter((cosmetic) => cosmetic.kind === kind);
}

function defaultOf(kind: CosmeticKind): CosmeticId {
  const found = COSMETICS.find((cosmetic) => cosmetic.kind === kind && cosmetic.default);
  // The registry's check holds one default per kind (crates/shared/src/cosmetics.rs).
  if (found === undefined) throw new Error(`the cosmetics registry has no default ${kind}`);
  return found.id;
}

export const DEFAULT_CARD_COSMETICS: Readonly<Record<CosmeticKind, CosmeticId>> = Object.freeze({
  foil: defaultOf("foil"),
  finish: defaultOf("finish"),
  border: defaultOf("border"),
  table: defaultOf("table"),
  field: defaultOf("field"),
  cardBack: defaultOf("cardBack"),
  starshipHull: defaultOf("starshipHull"),
  starshipLivery: defaultOf("starshipLivery"),
  starshipTrail: defaultOf("starshipTrail"),
  starshipPieceSkin: defaultOf("starshipPieceSkin"),
});

/**
 * R3335002: whether a cosmetic is earned only, never bought: the Jlorious one's (R2755000) and a Fleet track reward's
 * (`track`). No roll, pack, token or Chase Shard offers one; the server refuses it (CLAUDE.md rule 7), and the client
 * offers none.
 */
export function earnedOnly(cosmetic: {
  readonly kind: string;
  readonly jlorious?: boolean | undefined;
  readonly track?: string | null | undefined;
}): boolean {
  return cosmetic.jlorious === true || (cosmetic.track !== undefined && cosmetic.track !== null);
}

/** `id` when it is one of `kind`'s, and the kind's default otherwise: never an error. */
export function resolveCosmetic(kind: CosmeticKind, id: unknown): CosmeticId {
  const found = COSMETICS.find((cosmetic) => cosmetic.kind === kind && cosmetic.id === id);
  return found === undefined ? DEFAULT_CARD_COSMETICS[kind] : found.id;
}

/** Kind by kind: a short text is kept, known or not; anything else is the kind's default. */
export function normalizeCosmetics(raw: unknown): CardCosmetics {
  const record = raw !== null && typeof raw === "object" && !Array.isArray(raw) ? (raw as Record<string, unknown>) : {};
  const out: CardCosmetics = { ...DEFAULT_CARD_COSMETICS };
  for (const kind of COSMETIC_KINDS) {
    const value = record[kind];
    if (typeof value === "string" && value !== "" && value.length <= COSMETIC_ID_MAX_LENGTH) out[kind] = value;
  }
  // R10040000: no default stands in for it, or an account that never picked one would send Mr. Vanilla as its favorite.
  if (isPickText(record["portrait"])) out.portrait = record["portrait"];
  return out;
}

/** Absent, throwing or unparsable storage gives the defaults. */
function load(): CardCosmetics {
  return readStoredJson(COSMETICS_SETTINGS_KEY, normalizeCosmetics, () => ({ ...DEFAULT_CARD_COSMETICS }));
}

/**
 * R6984000: whether the last account-picks persist was refused, so the picks in memory are
 * newer than storage's. A kept persist, and a storage event replacing the picks, clears it.
 */
let cosmeticsUnsaved = false;

function persist(picks: CardCosmetics): void {
  // Quota, private mode or blocked storage: the picks still hold in memory for this page.
  // R6984000: the refusal is remembered, so the control that was used can say so.
  cosmeticsUnsaved = !setStored(COSMETICS_SETTINGS_KEY, JSON.stringify(picks));
}

let current: CardCosmetics | null = null;
const listeners = new Set<() => void>();
/**
 * R6984000: listeners of the account picks' kept/refused state alone. A retry that keeps the
 * picks tells these and not `listeners`, which the account sync (R633, R634) reads as a change.
 */
const cosmeticsUnsavedListeners = new Set<() => void>();
let storageListening = false;

/** The in-memory picks, loaded from storage once, on first read, and kept as storage holds them since. */
export function readCosmetics(): CardCosmetics {
  listenToStorage();
  current ??= load();
  return current;
}

/** Writes the kinds `patch` names; a null `portrait` clears the favorite hero (R10040000). */
export function writeCosmetics(patch: Partial<Record<CosmeticKind | "portrait", unknown>>): CardCosmetics {
  const merged: Record<string, unknown> = { ...readCosmetics() };
  for (const kind of COSMETIC_KINDS) {
    if (patch[kind] !== undefined) merged[kind] = patch[kind];
  }
  if (patch.portrait !== undefined) merged["portrait"] = patch.portrait;
  const next = normalizeCosmetics(merged);
  current = next;
  persist(next);
  for (const listener of [...listeners]) listener();
  notifyCosmeticsUnsaved();
  return next;
}

export function subscribeCosmetics(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useCosmetics(): CardCosmetics {
  return useSyncExternalStore(subscribeCosmetics, readCosmetics, readCosmetics);
}

function notifyCosmeticsUnsaved(): void {
  for (const listener of [...cosmeticsUnsavedListeners]) listener();
}

/** R6984000: calls `listener` after every write, storage event and retry, for the kept/refused state alone. */
export function subscribeCosmeticsUnsaved(listener: () => void): () => void {
  cosmeticsUnsavedListeners.add(listener);
  // The storage listener clears the flag when storage holds something else.
  listenToStorage();
  return () => {
    cosmeticsUnsavedListeners.delete(listener);
  };
}

/** R6984000: whether the device refused to keep the in-memory account picks. */
export function isCosmeticsUnsaved(): boolean {
  return cosmeticsUnsaved;
}

/**
 * R6984000: keeps the in-memory account picks again; true when storage kept them, so a refused
 * equip's Try again clears the notice, and false with storage still refusing.
 */
export function retryCosmeticsPersist(): boolean {
  if (current === null) return true;
  const before = cosmeticsUnsaved;
  cosmeticsUnsaved = !setStored(COSMETICS_SETTINGS_KEY, JSON.stringify(current));
  if (cosmeticsUnsaved !== before) notifyCosmeticsUnsaved();
  return !cosmeticsUnsaved;
}

/** R6984000: re-renders when the account picks' kept/refused state changes. */
export function useCosmeticsUnsaved(): boolean {
  return useSyncExternalStore(subscribeCosmeticsUnsaved, isCosmeticsUnsaved, isCosmeticsUnsaved);
}

// R1655000: the picks of each card sit in a store of their own, never in the `cosmetics` group the
// account syncs (settings/groups.ts, R633, R634), so an old client and a new one never overwrite each
// other's picks, and no settings reset touches them (R1579000).

export const CARD_PICKS_SETTINGS_KEY = "jackioh.cosmetics.cards.v1";

/**
 * What one card wears of its own. A kind it has no pick of is absent and wears its kind's default (R1953001;
 * the Full-art cards setting, for `fullArt`); an unknown id reads as the default. R2655000: `fullArt` is
 * `false`, `true` (the Epic full art) or a full art's id, kept as written; R2725000: or a version's id, and
 * `augments` the augment ids layered on it, as written. R3015005: a pick written since #3015 names one level
 * (`writeCardLevel`) and no augments; an older one is read by versions.ts's `levelOfPick`.
 */
export type CardPicks = {
  foil?: CosmeticId;
  finish?: CosmeticId;
  border?: CosmeticId;
  fullArt?: boolean | string;
  augments?: readonly string[];
};

/** One card's picks as stored: a short text is kept for each kind, known or not (as `normalizeCosmetics` keeps one). */
export type StoredCardPicks = { foil?: string; finish?: string; border?: string; fullArt?: boolean | string; augments?: readonly string[] };

/** R1834000: what one write changed of a card's picks, field by field: the new pick, or null where it was cleared. */
export type CardPickChange = {
  foil?: string | null;
  finish?: string | null;
  border?: string | null;
  fullArt?: boolean | string | null;
  augments?: readonly string[] | null;
};

const CARD_PICK_FIELDS = [...CARD_SLOT_KINDS, "fullArt", "augments"] as const;
const NO_PICKS: CardPicks = Object.freeze({});

/** Whether two stored values of one pick field are the same pick: equal, or two lists of the same ids in order. */
function samePick(a: StoredCardPicks[keyof StoredCardPicks], b: StoredCardPicks[keyof StoredCardPicks]): boolean {
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((id, at) => id === b[at]);
  return a === b;
}

function isPickText(value: unknown): value is string {
  return typeof value === "string" && value !== "" && value.length <= COSMETIC_ID_MAX_LENGTH;
}

/**
 * R2655000: a card's full-art pick as stored: a boolean, or a full art's id (R2715000: an Animated art's among them;
 * R2725000: a version's), known or not.
 */
function isFullArtPick(value: unknown): value is boolean | string {
  return (
    typeof value === "boolean" ||
    (isPickText(value) && [FULL_ART_ID_PREFIX, ANIMATED_ART_ID_PREFIX, VERSION_ID_PREFIX].some((prefix) => value.startsWith(prefix)))
  );
}

/** R2725000: a card's augments as stored (R3015005: an older pick's, read by `levelOfPick`): each an augment's id, known or not, once; none is no pick. */
function augmentPicks(value: unknown): string[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const ids: string[] = [];
  for (const id of value) if (isPickText(id) && id.startsWith(AUGMENT_ID_PREFIX) && !ids.includes(id)) ids.push(id);
  return ids.length === 0 ? undefined : ids;
}

function normalizeStoredPicks(raw: unknown): StoredCardPicks {
  const record = raw !== null && typeof raw === "object" && !Array.isArray(raw) ? (raw as Record<string, unknown>) : {};
  const out: StoredCardPicks = {};
  for (const kind of CARD_SLOT_KINDS) {
    const value = record[kind];
    if (isPickText(value)) out[kind] = value;
  }
  const fullArt = record["fullArt"];
  if (isFullArtPick(fullArt)) out.fullArt = fullArt;
  const augments = augmentPicks(record["augments"]);
  if (augments !== undefined) out.augments = augments;
  return out;
}

/** What a face reads of `stored`: each id known, an unknown one the kind's default (the card's word is final, as a deck's is). */
function resolveCardPicks(stored: StoredCardPicks): CardPicks {
  const out: CardPicks = {};
  for (const kind of CARD_SLOT_KINDS) {
    const id = stored[kind];
    if (id !== undefined) out[kind] = resolveCosmetic(kind, id);
  }
  if (stored.fullArt !== undefined) out.fullArt = stored.fullArt;
  if (stored.augments !== undefined) out.augments = stored.augments;
  return out;
}

/** The stored picks by card id, and what each reads as: one object per card, kept while the card's picks stand. */
type CardPicksState = { stored: Map<string, StoredCardPicks>; resolved: Map<string, CardPicks> };

/** What storage holds of every card's picks, as written: absent, throwing or unparsable storage holds none. */
function readStoredCardPicks(): Record<string, unknown> {
  // Unparsable or blocked storage, or a list or a primitive: no card has a pick of its own.
  return readStoredJson(
    CARD_PICKS_SETTINGS_KEY,
    (parsed) => (Array.isArray(parsed) ? {} : parsed),
    () => ({}),
  );
}

function cardPicksFrom(stored: Record<string, unknown>): CardPicksState {
  const state: CardPicksState = { stored: new Map(), resolved: new Map() };
  for (const [defId, raw] of Object.entries(stored)) {
    const picks = normalizeStoredPicks(raw);
    if (Object.keys(picks).length > 0) {
      state.stored.set(defId, picks);
      state.resolved.set(defId, resolveCardPicks(picks));
    }
  }
  return state;
}

function loadCardPicks(): CardPicksState {
  return cardPicksFrom(readStoredCardPicks());
}

let cardPicksState: CardPicksState | null = null;
/** Whether a write failed, so the picks in memory are newer than storage's. */
let cardPicksUnsaved = false;
const cardPicksListeners = new Set<() => void>();
/** R1834000: told of each write `updateCardPicks` makes, never of `replaceAllCardPicks`. */
const cardPickWriteListeners = new Set<(defId: string, change: CardPickChange) => void>();

function cardPicks(): CardPicksState {
  listenToStorage();
  cardPicksState ??= loadCardPicks();
  return cardPicksState;
}

/** `defId`'s own picks, as a face reads them: none for a card that has none. The same object until its picks change. */
export function readCardPicks(defId: string): CardPicks {
  return cardPicks().resolved.get(defId) ?? NO_PICKS;
}

function subscribeCardPicks(listener: () => void): () => void {
  cardPicksListeners.add(listener);
  return () => {
    cardPicksListeners.delete(listener);
  };
}

/**
 * R1956000: another tab wrote the account's or the cards' picks (a null key is a `localStorage.clear()`):
 * re-read and notify so every face wears it at once; what this page could not save gives way to storage.
 */
function onCosmeticsStorage(event: StorageEvent): void {
  const key = event.key;
  if (key === null || key === COSMETICS_SETTINGS_KEY) {
    current = load();
    // R6984000: storage holds something else now, so nothing this page wrote is owed to it.
    cosmeticsUnsaved = false;
    for (const listener of [...listeners]) listener();
    notifyCosmeticsUnsaved();
  }
  if (key === null || key === CARD_PICKS_SETTINGS_KEY) {
    cardPicksState = loadCardPicks();
    cardPicksUnsaved = false;
    for (const listener of [...cardPicksListeners]) listener();
  }
}

/**
 * The first read of either store installs the one window "storage" listener for the page's life: the stores
 * keep what storage holds even with no face mounted, so a later face draws a pick another tab made meanwhile.
 */
function listenToStorage(): void {
  if (storageListening || typeof window === "undefined") return;
  window.addEventListener("storage", onCosmeticsStorage);
  storageListening = true;
}

export function useCardPicks(defId: string): CardPicks {
  return useSyncExternalStore(subscribeCardPicks, () => readCardPicks(defId), () => readCardPicks(defId));
}

/** R6984000: whether the device refused to keep the in-memory card picks. */
export function isCardPicksUnsaved(): boolean {
  return cardPicksUnsaved;
}

/** R6984000: calls `listener` after every change to the picks' kept/refused state. */
export function subscribeCardPicksUnsaved(listener: () => void): () => void {
  cardPicksListeners.add(listener);
  return () => {
    cardPicksListeners.delete(listener);
  };
}

/**
 * R6984000: keeps the in-memory card picks again; true when storage kept them, so a refused
 * equip's Try again clears the notice, and false with storage still refusing.
 */
export function retryCardPicksPersist(): boolean {
  if (!cardPicksUnsaved) return true;
  const state = cardPicks();
  const before = cardPicksUnsaved;
  cardPicksUnsaved = !setStored(CARD_PICKS_SETTINGS_KEY, JSON.stringify(Object.fromEntries(state.stored)));
  if (cardPicksUnsaved !== before) {
    for (const listener of [...cardPicksListeners]) listener();
  }
  return !cardPicksUnsaved;
}

/** R6984000: re-renders when the card picks' kept/refused state changes. */
export function useCardPicksUnsaved(): boolean {
  return useSyncExternalStore(subscribeCardPicksUnsaved, isCardPicksUnsaved, isCardPicksUnsaved);
}

/**
 * What storage holds now, so a pick another tab wrote since this page read stands: as written, and as
 * read. After a failed write the picks live in memory alone, and what storage holds would forget them.
 */
function currentCardPicks(): { written: Record<string, unknown>; state: CardPicksState } {
  if (localStorageOrNull() !== null && !cardPicksUnsaved) {
    const written = readStoredCardPicks();
    return { written, state: cardPicksFrom(written) };
  }
  return { written: Object.fromEntries(cardPicks().stored) as Record<string, unknown>, state: cardPicks() };
}

/**
 * Changes `defId`'s stored picks by `change`, from what storage holds now. It rewrites only the
 * fields this client knows of `defId`'s entry, so a newer client's kinds are kept.
 */
function updateCardPicks(defId: string, change: (picks: StoredCardPicks) => void): void {
  const { written, state } = currentCardPicks();
  cardPicksState = state;
  const before = state.stored.get(defId) ?? {};
  const picks: StoredCardPicks = { ...before };
  change(picks);
  const changed = CARD_PICK_FIELDS.filter((field) => !samePick(before[field], picks[field]));
  if (changed.length === 0) return;
  if (Object.keys(picks).length === 0) {
    state.stored.delete(defId);
    state.resolved.delete(defId);
  } else {
    state.stored.set(defId, picks);
    state.resolved.set(defId, resolveCardPicks(picks));
  }
  const raw = written[defId];
  const entry: Record<string, unknown> = raw !== null && typeof raw === "object" && !Array.isArray(raw) ? { ...raw } : {};
  for (const field of CARD_PICK_FIELDS) {
    if (picks[field] === undefined) delete entry[field];
    else entry[field] = picks[field];
  }
  if (Object.keys(entry).length === 0) delete written[defId];
  else written[defId] = entry;
  // Quota, private mode or blocked storage: the picks still hold in memory for this page.
  cardPicksUnsaved = !setStored(CARD_PICKS_SETTINGS_KEY, JSON.stringify(written));
  for (const listener of [...cardPicksListeners]) listener();
  const sent: Record<string, string | boolean | readonly string[] | null> = {};
  for (const field of changed) sent[field] = picks[field] ?? null;
  for (const listener of [...cardPickWriteListeners]) listener(defId, sent as CardPickChange);
}

/** Sets `defId`'s `kind` pick to `id`, or clears it with null, which leaves it to the kind's default. */
export function writeCardPick(defId: string, kind: CardSlotKind, id: CosmeticId | null): void {
  updateCardPicks(defId, (picks) => {
    if (id !== null && isPickText(id)) picks[kind] = id;
    else delete picks[kind];
  });
}

/**
 * Sets `defId`'s full-art pick: `false` for none, `true` for its Epic, or a full art's id (R2655000,
 * `fullArtPickOf`); null clears the pick, which leaves it to the Full-art cards setting.
 */
export function writeCardFullArt(defId: string, pick: boolean | string | null): void {
  updateCardPicks(defId, (picks) => {
    if (isFullArtPick(pick)) picks.fullArt = pick;
    else delete picks.fullArt;
  });
}

/**
 * R3015005: sets `defId`'s level in one write, `id` a level's or null for the normal face (`false`), and clears its
 * older augments, as the server's `PUT /api/card-picks` takes a level: so a pick made before #3015 becomes the one
 * level it names on its first edit.
 */
export function writeCardLevel(defId: string, id: string | null): void {
  updateCardPicks(defId, (picks) => {
    picks.fullArt = id !== null && isFullArtPick(id) ? id : false;
    delete picks.augments;
  });
}

/** R1834000: every card's stored picks by card id, as the device holds them now, an id this client does not know kept. */
export function readAllCardPicks(): Record<string, StoredCardPicks> {
  return Object.fromEntries(currentCardPicks().state.stored);
}

/**
 * R1834000: puts `picks` (the account's copy) in place of every card's. A card whose picks did not
 * change keeps the object a face read. It tells no write listener: the account's answer is never sent back to it.
 */
export function replaceAllCardPicks(picks: Readonly<Record<string, unknown>>): void {
  const before = cardPicks();
  const next = cardPicksFrom(picks as Record<string, unknown>);
  for (const [defId, stored] of next.stored) {
    const held = before.stored.get(defId);
    const kept = before.resolved.get(defId);
    if (held !== undefined && kept !== undefined && CARD_PICK_FIELDS.every((field) => samePick(held[field], stored[field]))) {
      next.resolved.set(defId, kept);
    }
  }
  cardPicksState = next;
  // Quota, private mode or blocked storage: the picks still hold in memory for this page.
  cardPicksUnsaved = !setStored(CARD_PICKS_SETTINGS_KEY, JSON.stringify(Object.fromEntries(next.stored)));
  for (const listener of [...cardPicksListeners]) listener();
}

/** R1834000: calls `listener` with the card and what changed after every write of a card's picks on this page. */
export function subscribeCardPickWrites(listener: (defId: string, change: CardPickChange) => void): () => void {
  cardPickWriteListeners.add(listener);
  return () => {
    cardPickWriteListeners.delete(listener);
  };
}

/** The cosmetic ids the viewer owns on each card, past the defaults and starters that every account owns on every card. */
export type OwnedByCard = ReadonlyMap<string, ReadonlySet<string>>;

/** The cosmetics the faces below a `FullArtOwned` may wear: `"every"` (practice, hotseat, R1310004's builds) or the ledger's. */
export type CardOwnership = "every" | OwnedByCard;

/** R1655000: what the faces below it own; `"every"` with none above it. Provided by `FullArtOwned` (fullArt.ts). */
export const OwnershipContext = createContext<CardOwnership>("every");

/**
 * R1834004: the loadout of the seat owning the copy drawn below, which its not-`worn` faces wear; null with
 * none above or where the board says the copy draws the defaults (game/wearer.ts). Provided by `TheirCopy` (loadouts.ts).
 */
export const TheirCopyContext = createContext<SeatLoadout | null>(null);

/**
 * Whether `cosmeticId` is the viewer's on the card `defId`: a default or a starter always is (every
 * account owns them on every card, §14.2), and so is one the ledger lists on that card (R2725002, R3015006: a retired
 * row lists the levels it maps to, `ownedCardCosmetics`). R2725001: a level only where it is offered, even where
 * every cosmetic counts as owned.
 */
export function ownsCosmetic(owned: CardOwnership, defId: string, cosmeticId: string): boolean {
  if (isOfferedId(cosmeticId) && !offeredOn(cosmeticId, defId)) return false;
  if (owned === "every") return true;
  const found = COSMETICS.find((cosmetic) => cosmetic.id === cosmeticId);
  if (found === undefined || ("card" in found && found.card !== defId)) return false;
  return found.default || found.starter || owned.get(defId)?.has(cosmeticId) === true;
}

/**
 * Whether the viewer may equip `cosmeticId` on the card `defId`: true wherever every cosmetic counts as owned. Any text
 * is asked (R3015007: a ladder's level ids among them), an id it does not know owned nowhere.
 */
export function useCanEquip(): (defId: string, cosmeticId: string) => boolean {
  const owned = useContext(OwnershipContext);
  return useCallback((defId, cosmeticId) => ownsCosmetic(owned, defId, cosmeticId), [owned]);
}

/**
 * What `face` wears, each kind a known id: the defaults where `picks` is null (not the viewer's own), the
 * default foil with a rarity foil (Mythic, Radiant), the default finish and border on a Radiant face (its
 * gold is its own). R1655000: a kind `card` picks that `owns` takes is the card's pick, else `picks`.
 */
export function wornCosmetics(
  face: FaceModel,
  picks: CardCosmetics | null,
  card: CardPicks = NO_PICKS,
  owns: (cosmeticId: string) => boolean = () => true,
  rarityFoil: boolean = CARD_SETTINGS_DEFAULTS.rarityFoil,
): Record<CardSlotKind, CosmeticId> {
  if (picks === null) {
    return { foil: DEFAULT_CARD_COSMETICS.foil, finish: DEFAULT_CARD_COSMETICS.finish, border: DEFAULT_CARD_COSMETICS.border };
  }
  const pickOf = (kind: CardSlotKind): string => {
    const own = card[kind];
    if (own !== undefined && owns(own)) return own;
    // R1833000: what lies under the card's pick is worn only where it is owned on this card.
    return owns(picks[kind]) ? picks[kind] : DEFAULT_CARD_COSMETICS[kind];
  };
  return {
    foil: foilFor(face, true, rarityFoil) === "none" ? resolveCosmetic("foil", pickOf("foil")) : DEFAULT_CARD_COSMETICS.foil,
    finish: face.radiant ? DEFAULT_CARD_COSMETICS.finish : resolveCosmetic("finish", pickOf("finish")),
    border: face.radiant ? DEFAULT_CARD_COSMETICS.border : resolveCosmetic("border", pickOf("border")),
  };
}

// R1297000: the deck slots.

/** The picks a saved deck carries, as the server and the deckbuilder's mirror hold them. */
export type DeckCosmeticFields = {
  tableCosmetic?: string | null;
  fieldCosmetic?: string | null;
  cardBackCosmetic?: string | null;
};

/** A deck's picks by slot: `null` where it has none, which the account's choice fills. */
export type DeckCosmetics = Readonly<Record<DeckSlotKind, string | null>>;

export function deckCosmeticsOf(fields: DeckCosmeticFields): DeckCosmetics | null {
  const picks: DeckCosmetics = {
    table: fields.tableCosmetic ?? null,
    field: fields.fieldCosmetic ?? null,
    cardBack: fields.cardBackCosmetic ?? null,
  };
  return DECK_SLOT_KINDS.every((kind) => typeof picks[kind] !== "string") ? null : picks;
}

export function pickedDeckCosmetics(raw: unknown): DeckCosmeticFields {
  const record = raw !== null && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  const keep = (value: unknown): string | undefined =>
    typeof value === "string" && value !== "" && value.length <= COSMETIC_ID_MAX_LENGTH ? value : undefined;
  const table = keep(record["tableCosmetic"]);
  const field = keep(record["fieldCosmetic"]);
  const cardBack = keep(record["cardBackCosmetic"]);
  return {
    ...(table === undefined ? {} : { tableCosmetic: table }),
    ...(field === undefined ? {} : { fieldCosmetic: field }),
    ...(cardBack === undefined ? {} : { cardBackCosmetic: cardBack }),
  };
}

export function deckCosmeticPatch(kind: DeckSlotKind, id: string | null): DeckCosmeticFields {
  switch (kind) {
    case "table":
      return { tableCosmetic: id };
    case "field":
      return { fieldCosmetic: id };
    case "cardBack":
      return { cardBackCosmetic: id };
  }
}

/**
 * `kind`'s id to draw: the deck's pick (even an unknown id, which draws as the default), else the account's,
 * else the default. R1833000: a pick `owns` refuses draws as the default too.
 */
export function resolveDeckCosmetic(
  kind: DeckSlotKind,
  deck: DeckCosmetics | null | undefined,
  account: CardCosmetics,
  owns: (cosmeticId: string) => boolean = () => true,
): CosmeticId {
  const id = resolveCosmetic(kind, deck?.[kind] ?? account[kind]);
  return owns(id) ? id : DEFAULT_CARD_COSMETICS[kind];
}

/** The deck slots a side wears: the defaults when `worn` is false (a side with no loadout to wear, game/wearer.ts), and each pick `owns` refuses. */
export function wornDeckCosmetics(
  worn: boolean,
  deck: DeckCosmetics | null | undefined,
  account: CardCosmetics,
  owns: (cosmeticId: string) => boolean = () => true,
): Record<DeckSlotKind, CosmeticId> {
  if (!worn) {
    return { table: DEFAULT_CARD_COSMETICS.table, field: DEFAULT_CARD_COSMETICS.field, cardBack: DEFAULT_CARD_COSMETICS.cardBack };
  }
  return {
    table: resolveDeckCosmetic("table", deck, account, owns),
    field: resolveDeckCosmetic("field", deck, account, owns),
    cardBack: resolveDeckCosmetic("cardBack", deck, account, owns),
  };
}

// R1833000: the account cosmetics the viewer owns. While ownership decides (`FULL_ART_GATED`),
// ownedFullArt.ts mounts `AccountCosmeticsOwned` over every gated screen from `GET /api/cosmetics`'
// account list; with none above it (practice, hotseat, R1310004's builds) every one counts as owned.

/** What the pickers and sides below an `AccountCosmeticsOwned` own: `"every"`, or the account cosmetic ids its ledger lists. */
export type AccountOwnership = "every" | ReadonlySet<string>;

const AccountOwnershipContext = createContext<AccountOwnership>("every");

/** R1833000: the pickers and sides below it own the account cosmetics `owned` holds; `"every"` with none above it. */
export function AccountCosmeticsOwned({ owned, children }: { owned: AccountOwnership; children?: ReactNode }): ReactElement {
  return createElement(AccountOwnershipContext.Provider, { value: owned }, children);
}

/** Whether the viewer owns the account cosmetic `id`: a default or a starter always does (every account owns them, §14.2). */
export function ownsAccountCosmetic(owned: AccountOwnership, id: string): boolean {
  if (owned === "every") return true;
  const found = COSMETICS.find((cosmetic) => cosmetic.id === id);
  if (found === undefined) return false;
  return found.default || found.starter || owned.has(id);
}

/** R1833000: whether the viewer owns an account cosmetic, as the `AccountCosmeticsOwned` above it says. */
export function useOwnsAccountCosmetic(): (id: string) => boolean {
  const owned = useContext(AccountOwnershipContext);
  return useCallback((id) => ownsAccountCosmetic(owned, id), [owned]);
}

// R3335000: the Starship slots, account-wide picks a launched Starship wears (cards/art/starshipLooks.ts).

/**
 * The Starship look a face wears: when `worn` (the viewer's own card), the account's picks, each one `owns` refuses or
 * an id this client does not know its kind's default (R1833000); else `seat`'s, the frozen loadout of the seat that
 * owns the copy (R1834004, which the server judged, R1834001), each unknown id its default; else every default.
 */
export function wornStarshipLook(
  worn: boolean,
  account: CardCosmetics,
  seat: CardCosmetics | null,
  owns: (cosmeticId: string) => boolean = () => true,
): StarshipLook {
  const pickOf = (kind: StarshipSlotKind): CosmeticId => {
    if (worn) {
      const id = resolveCosmetic(kind, account[kind]);
      return owns(id) ? id : DEFAULT_CARD_COSMETICS[kind];
    }
    return seat === null ? DEFAULT_CARD_COSMETICS[kind] : resolveCosmetic(kind, seat[kind]);
  };
  return {
    starshipHull: pickOf("starshipHull"),
    starshipLivery: pickOf("starshipLivery"),
    starshipTrail: pickOf("starshipTrail"),
    starshipPieceSkin: pickOf("starshipPieceSkin"),
  };
}

/**
 * R3335000: the Starship look a face wears (`wornStarshipLook`): the account's owned picks when `worn`, below a
 * `TheirCopy` that seat's, else the defaults. R9235000: the defaults with `plain`. Its hooks run on every face.
 */
export function useStarshipLook(worn: boolean, plain: boolean = false): StarshipLook {
  const account = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  const theirs = useContext(TheirCopyContext);
  return wornStarshipLook(worn && !plain, account, plain ? null : (theirs?.seat ?? null), owns);
}

/**
 * R1833000: the finishes and borders that move (cosmetics.css), each using its face's foil slot: the
 * Legendary and Mythic ones (R1953001: Gilded edge among them).
 */
export const MOVING_FINISHES_AND_BORDERS: ReadonlySet<string> = new Set([
  "finish-gilded-edge",
  "finish-obsidian",
  "finish-starlit",
  "border-filigree",
  "border-celestial",
]);

/** R1953001: whether `id` is a chase, a Legendary or Mythic cosmetic (the registry's mark, R1333000), every one of which moves. */
export function isChaseCosmetic(id: string): boolean {
  return COSMETICS.find((cosmetic) => cosmetic.id === id)?.chase === true;
}

/**
 * R2715001: whether a face may move now: it wants to move some art or cosmetic, neither the Reduce motion setting nor
 * the system asks for reduced motion, and it holds one of the slots. R2944002: Immersive's depth uses the same slot.
 * R3340000: every moving part of one face (art, foil, finish, border and a Starship's shipyard) shares this one claim,
 * ranked by `rank` (motionSlots.ts), the hand's and the board's alike. A hidden tab holds every face still, so frees its
 * slot; Fx intensity "Off" and the Effects setting's Reduce motion do too, and at "Low" only a face that ranks first, a
 * Mythic or a Legendary may claim. `enabled` keeps the settings verdict apart from `moving`, so whole-art pointer
 * reactions may answer on a permitted face without a slot while every setting that says still remains final.
 */
export type FaceMotion = { enabled: boolean; moving: boolean };

export function useArtMotion(wanted: boolean, rank: SlotRank = REST_RANK): FaceMotion {
  const panel = useSetting("reduceMotion");
  const system = useOsReducedMotion();
  const visible = usePageVisible();
  const [{ intensity, motion }] = useFxSettings();
  const intensityAllows =
    motion === "reduce" || intensity === "off" ? false : intensity === "low" ? rank.hovered || rank.rarity !== null : true;
  const enabled = wanted && !panel && !system && visible && intensityAllows;
  return { enabled, moving: useMotionSlot(enabled, rank) };
}

/**
 * R5389000: whether a host's looping decorations run now: it has some (`wanted`, `cost` of them), the page is showing,
 * neither Reduce motion, the system's reduced motion nor Low graphics holds them, and its one claim on the loop budget
 * (motionSlots.ts's `useLoopSlot`, ranked by `rank`, aged by `look`) fits. A host that does not run them holds them still.
 */
export function useLoopMotion(wanted: boolean, rank: LoopRank, cost: number, look: string): boolean {
  const panel = useSetting("reduceMotion");
  const system = useOsReducedMotion();
  const low = useSetting("lowGraphics");
  const visible = usePageVisible();
  return useLoopSlot(wanted && !panel && !system && !low && visible, rank, cost, look);
}

/** The attributes a face wears for its cosmetics: none at all for the defaults. */
export type CosmeticAttributes = {
  "data-cosmetic-foil"?: CosmeticId;
  "data-cosmetic-motion"?: "animated" | "static";
  "data-finish"?: CosmeticId;
  "data-frame"?: CosmeticId;
};

/** The cosmetics a face wears before its one face-level motion decision is applied. */
export type CosmeticAppearance = {
  attributes: Omit<CosmeticAttributes, "data-cosmetic-motion">;
  animates: boolean;
};

/**
 * The card whose picks a face's owner wears: its generator's (R1956001), else the card it is, whatever was fused
 * into it (R9157000, R8880000). Cards fused together are no other card, so a Fused token wears none.
 */
function pickSourceOf(face: FaceModel): string {
  return face.createdBy ?? identityOf(face.defId);
}

/**
 * A face's cosmetic attributes: when `worn`, the card's own picks (R1655000) where owned, over its kinds'
 * defaults (R1953001); a Created card's are its generator's (R1956001), and a Dormant Starship in play's its
 * own, whatever is fused into it (R8880000). Below a `TheirCopy` and not `worn`:
 * that seat's picks, all owned (R1834001, R1834004), a Battlegrounds rewrite's its original's (R9962000). Rarity rules hold over both; `animatedFoil` stills a
 * foil and a moving finish or border (R1833000). It claims no slot: CardFace or MinionFace combines `animates` with
 * every other moving part of the face and makes one ranked claim (R3340000). Its hooks run on every face, worn or not.
 * R9235000: with `plain` it wears no foil, finish or border.
 */
export function useCosmeticAppearance(face: FaceModel, worn: boolean, plain: boolean = false): CosmeticAppearance {
  const { rarityFoil } = useCardSettings();
  const source = pickSourceOf(face);
  const card = useCardPicks(source);
  const owned = useContext(OwnershipContext);
  const theirs = useContext(TheirCopyContext);
  const wears = plain
    ? wornCosmetics(face, null)
    : !worn && theirs !== null
      ? wornCosmetics(face, DEFAULT_CARD_COSMETICS, theirs.cards[pickIdOf(face.defId)], () => true, rarityFoil)
      : wornCosmetics(face, worn ? DEFAULT_CARD_COSMETICS : null, card, (id) => ownsCosmetic(owned, source, id), rarityFoil);
  const foiled = wears.foil !== DEFAULT_CARD_COSMETICS.foil;
  const animates = foiled || MOVING_FINISHES_AND_BORDERS.has(wears.finish) || MOVING_FINISHES_AND_BORDERS.has(wears.border);
  return {
    animates,
    attributes: {
      ...(foiled ? { "data-cosmetic-foil": wears.foil } : {}),
      ...(wears.finish === DEFAULT_CARD_COSMETICS.finish ? {} : { "data-finish": wears.finish }),
      ...(wears.border === DEFAULT_CARD_COSMETICS.border ? {} : { "data-frame": wears.border }),
    },
  };
}

/** R3340000: applies this face's one motion result to the cosmetics it wears. */
export function cosmeticAttributes(appearance: CosmeticAppearance, moving: boolean): CosmeticAttributes {
  return {
    ...appearance.attributes,
    ...(appearance.animates ? { "data-cosmetic-motion": moving ? "animated" : "static" } : {}),
  };
}

/** Test seam: drops the in-memory picks, the cards' among them, the listeners, the storage listener and every motion slot. */
export function resetCosmeticsForTests(): void {
  current = null;
  cosmeticsUnsaved = false;
  listeners.clear();
  cosmeticsUnsavedListeners.clear();
  cardPicksState = null;
  cardPicksUnsaved = false;
  cardPicksListeners.clear();
  cardPickWriteListeners.clear();
  if (storageListening) window.removeEventListener("storage", onCosmeticsStorage);
  storageListening = false;
  resetMotionSlotsForTests();
}
