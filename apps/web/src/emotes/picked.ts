// R10041001: the hand of emotes the player picked, kept on the device and synced as the account's `emotes` settings group
// (settings/groups.ts, R633). The store keeps what it is given, slot by slot, an id this client does not know included, as
// `cards/cosmetics.ts` keeps one; the server judges the hand when it is saved and again as a match freezes it
// (R10041000). No engine, art or sound here: the first load reaches it.

import { useSyncExternalStore } from "react";

import { EMOTE_HAND_SIZE, EMOTE_HAND_VOICE, type EmoteId } from "@jackioh/shared";

import { localStorageOrNull, readStoredJson, setStored } from "../net/storage.ts";
import { COSMETIC_ID_MAX_LENGTH } from "../wire/generated/cosmetics.ts";
import { ownsEmote } from "./collected.ts";
import { pickedHand } from "./hand.ts";

export const PICKED_EMOTES_STORAGE_KEY = "jackioh.emotes.v1";
/** R10041000: `<key>.<game>` holds the hand a Tower or Dungeon fight began with. */
export const FIGHT_EMOTES_STORAGE_KEY = "jackioh.emotes.fight";

/** The slots of a hand, as the server names them (`EMOTE_HAND_KEYS`): its voice lines, then its emoji. */
export const EMOTE_SLOTS: readonly string[] = Array.from({ length: EMOTE_HAND_SIZE }, (_, at) =>
  at < EMOTE_HAND_VOICE ? `voice${String(at + 1)}` : `emoji${String(at - EMOTE_HAND_VOICE + 1)}`,
);

/** The hand as stored, a text per slot; no slot at all is no pick. */
export type EmoteSlots = Readonly<Record<string, string>>;

const NO_SLOTS: EmoteSlots = Object.freeze({});

function normalize(raw: Record<string, unknown>): EmoteSlots {
  const out: Record<string, string> = {};
  for (const slot of EMOTE_SLOTS) {
    const value = raw[slot];
    if (typeof value === "string" && value !== "" && value.length <= COSMETIC_ID_MAX_LENGTH) out[slot] = value;
  }
  return out;
}

let current: EmoteSlots | null = null;
const listeners = new Set<() => void>();
let storageListening = false;

function load(): EmoteSlots {
  return readStoredJson(PICKED_EMOTES_STORAGE_KEY, normalize, () => NO_SLOTS);
}

function notify(): void {
  for (const listener of [...listeners]) listener();
}

/** Another tab's pick is this one's too. */
function listenToStorage(): void {
  if (storageListening || typeof window === "undefined") return;
  storageListening = true;
  window.addEventListener("storage", (event) => {
    if (event.key !== null && event.key !== PICKED_EMOTES_STORAGE_KEY) return;
    if (event.storageArea !== null && event.storageArea !== localStorageOrNull()) return;
    current = load();
    notify();
  });
}

export function readEmoteSlots(): EmoteSlots {
  listenToStorage();
  current ??= load();
  return current;
}

/** Replaces the whole pick (R634's group is whole too); `{}` takes it back, and the next game deals a hand (R1341). */
export function writeEmoteSlots(slots: Readonly<Record<string, unknown>>): void {
  listenToStorage();
  current = normalize(slots);
  // Blocked or full storage: the pick holds for this page, and the account keeps it.
  setStored(PICKED_EMOTES_STORAGE_KEY, JSON.stringify(current));
  notify();
}

export function subscribeEmoteSlots(listener: () => void): () => void {
  listenToStorage();
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useEmoteSlots(): EmoteSlots {
  return useSyncExternalStore(subscribeEmoteSlots, readEmoteSlots, readEmoteSlots);
}

/** The slots' emotes slot by slot when they are a hand every emote of which `owns` allows, else null: no pick. */
export function handInSlots(slots: EmoteSlots, owns: (cosmeticId: string) => boolean = () => true): readonly EmoteId[] | null {
  const ids = EMOTE_SLOTS.map((slot) => slots[slot]);
  const hand = pickedHand(ids);
  if (hand === null || !hand.every((emote) => ownsEmote(emote, owns))) return null;
  return ids as readonly EmoteId[];
}

/** `hand` as the store keeps it: its voice lines in their slots, then its emoji. */
export function slotsOf(hand: readonly EmoteId[]): EmoteSlots {
  return Object.fromEntries(EMOTE_SLOTS.map((slot, at) => [slot, hand[at] ?? ""]));
}

/** R10041000: the picked hand in the pool's order, as a game on this device brings it; null deals one (R1341). */
export function pickedEmoteHand(): readonly EmoteId[] | null {
  return pickedHand(EMOTE_SLOTS.map((slot) => readEmoteSlots()[slot]));
}

/**
 * R10041000: the hand a Tower or Dungeon fight brings, fixed at its first deal: a fight resumed on its `seed` after a
 * reload brings the one it began with, whatever was picked since.
 */
export function fightEmoteHand(game: "tower" | "dungeon", seed: string): readonly EmoteId[] | null {
  const key = `${FIGHT_EMOTES_STORAGE_KEY}.${game}`;
  const kept = readStoredJson<{ hand: readonly EmoteId[] | null } | null>(
    key,
    (raw) => (raw.seed === seed ? { hand: pickedHand(raw.hand) } : null),
    () => null,
  );
  if (kept !== null) return kept.hand;
  const hand = pickedEmoteHand();
  setStored(key, JSON.stringify({ seed, hand }));
  return hand;
}

/** R10041000: `hand` as a practice config carries it: nothing for no pick. */
export function emoteHandField(hand: readonly EmoteId[] | null): { emoteHand?: readonly EmoteId[] } {
  return hand === null ? {} : { emoteHand: hand };
}

export function resetPickedEmotesForTests(): void {
  current = null;
}
