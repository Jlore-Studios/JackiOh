// Device statistics (SPEC R639) are optional, untrusted localStorage: malformed data is empty and
// failed persistence stays in memory. Re-read before writes so concurrent tabs retain both games.

import { useSyncExternalStore } from "react";

import { PLAYER_STATS_KEY, PLAYER_STATS_VERSION } from "./config.ts";
import {
  CARD_COUNTERS,
  EMPTY_STATS,
  addGame,
  type CardCounters,
  type GameLog,
  type GameOutcome,
  type PlayerStats,
} from "./model.ts";
import { isRecord, isSafeKey } from "../wire/json.ts";
import { getStored, setStored } from "../net/storage.ts";

let snapshot: PlayerStats | null = null;

/** Whether the last write reached storage: while it did not, the in-memory copy is the newer one. */
let lastPersistOk = true;

const listeners = new Set<() => void>();
let storageListening = false;

function count(value: unknown): number {
  return typeof value === "number" && Number.isSafeInteger(value) && value > 0 ? value : 0;
}

/** One card's counters; one missing (stored before R1582000) or not a whole positive number reads as 0. */
function parseCounters(raw: unknown): CardCounters | null {
  if (!isRecord(raw)) return null;
  const counters = Object.fromEntries(CARD_COUNTERS.map((counter) => [counter, count(raw[counter])])) as Record<
    (typeof CARD_COUNTERS)[number],
    number
  >;
  return CARD_COUNTERS.every((counter) => counters[counter] === 0) ? null : Object.freeze(counters);
}

/** R1743000: a card id's whole positive count, for each entry that has one. */
function parseCounts(raw: unknown): Record<string, number> {
  if (!isRecord(raw)) return {};
  const counts: Record<string, number> = {};
  for (const [id, value] of Object.entries(raw)) {
    if (!isSafeKey(id)) continue;
    const n = count(value);
    if (n > 0) counts[id] = n;
  }
  return counts;
}

export function parsePlayerStats(raw: unknown): PlayerStats {
  try {
    let value: unknown = raw;
    if (typeof value === "string") {
      try {
        value = JSON.parse(value) as unknown;
      } catch {
        return EMPTY_STATS;
      }
    }
    if (!isRecord(value) || value.v !== PLAYER_STATS_VERSION) return EMPTY_STATS;
    const cards: Record<string, CardCounters> = {};
    if (isRecord(value.cards)) {
      for (const [id, counters] of Object.entries(value.cards)) {
        if (!isSafeKey(id)) continue;
        const parsed = parseCounters(counters);
        if (parsed !== null) cards[id] = parsed;
      }
    }
    return Object.freeze({
      games: count(value.games),
      wins: count(value.wins),
      losses: count(value.losses),
      draws: count(value.draws),
      cards: Object.freeze(cards),
      streak: count(value.streak),
      bestStreak: count(value.bestStreak),
      longestGame: count(value.longestGame),
      longestGamePlayed: Object.freeze(parseCounts(value.longestGamePlayed)),
    });
  } catch {
    return EMPTY_STATS;
  }
}

function loadStored(): PlayerStats {
  try {
    const raw = getStored(PLAYER_STATS_KEY);
    return raw === null ? EMPTY_STATS : parsePlayerStats(raw);
  } catch {
    return EMPTY_STATS;
  }
}

function persist(stats: PlayerStats): boolean {
  // Storage unavailable: the in-memory value stays.
  return setStored(PLAYER_STATS_KEY, JSON.stringify({ v: PLAYER_STATS_VERSION, ...stats }));
}

function notify(): void {
  for (const listener of [...listeners]) listener();
}

export function readPlayerStats(): PlayerStats {
  if (snapshot === null) snapshot = loadStored();
  return snapshot;
}

export function recordGame(log: GameLog, outcome: GameOutcome): PlayerStats {
  // Re-read before writes so concurrent tabs retain both games; but when the last write
  // never reached storage, storage holds nothing newer, so the in-memory copy is the base.
  const next = addGame(lastPersistOk ? loadStored() : (snapshot ?? loadStored()), log, outcome);
  snapshot = next;
  lastPersistOk = persist(next);
  notify();
  return next;
}

export function resetPlayerStats(): PlayerStats {
  snapshot = EMPTY_STATS;
  lastPersistOk = persist(EMPTY_STATS);
  notify();
  return EMPTY_STATS;
}

function onStorage(event: StorageEvent): void {
  if (typeof event.key === "string" && event.key !== PLAYER_STATS_KEY) return;
  snapshot = typeof event.newValue === "string" ? parsePlayerStats(event.newValue) : loadStored();
  notify();
}

export function subscribePlayerStats(listener: () => void): () => void {
  listeners.add(listener);
  if (!storageListening) {
    window.addEventListener("storage", onStorage);
    storageListening = true;
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && storageListening) {
      window.removeEventListener("storage", onStorage);
      storageListening = false;
      // Nothing hears other tabs' writes now: drop the copy so the next read loads
      // what the device holds instead of serving what this tab last saw. While the
      // last write never reached storage, the in-memory copy is the newer one, so keep it.
      if (lastPersistOk) snapshot = null;
    }
  };
}

export function usePlayerStats(): PlayerStats {
  return useSyncExternalStore(subscribePlayerStats, readPlayerStats, () => EMPTY_STATS);
}

export function dropPlayerStatsCache(): void {
  snapshot = null;
  lastPersistOk = true;
}
