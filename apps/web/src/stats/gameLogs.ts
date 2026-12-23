// R8940000: the logs of games not yet counted, kept on the device under each game's id and viewer's seat, so a game
// that ends while its board is closed still counts when it is next opened. Optional, untrusted localStorage, as
// `store.ts`'s: a malformed map or entry reads as not there. Every call reads storage afresh, so two tabs on one
// game share one entry. A log holds only what its viewer's `PlayerView` showed (R97).

import type { PlayerId } from "@jackioh/shared";

import { getStoredRaw, parseStoredJson, setStored } from "../net/storage.ts";
import { isRecord, isStringArray } from "../wire/json.ts";
import { GAME_LOGS_KEY, GAME_LOGS_MAX, GAME_LOGS_VERSION } from "./config.ts";
import { EMPTY_LOG, type GameLog } from "./model.ts";
import { count, parseCounts } from "./store.ts";

type Entry = { readonly key: string; readonly log: GameLog };

/** One entry per game and seat: two accounts sharing a browser can play each other. */
export function gameLogKey(gameId: string, viewer: PlayerId): string {
  return `${gameId}:${viewer}`;
}

/**
 * A stored log, field by field over `EMPTY_LOG`'s, so a counter added later reads empty. `attackers` is this
 * turn's attacks, which a turn passing while the board is closed would leave stale: never read back.
 */
function parseLog(raw: Record<string, unknown>): GameLog {
  const fields = Object.entries(EMPTY_LOG).map(([field, empty]): [string, unknown] => {
    const value = raw[field];
    if (field === "attackers") return [field, empty];
    if (field === "turns") return [field, count(value)];
    if (Array.isArray(empty)) return [field, isStringArray(value) ? value : empty];
    return [field, parseCounts(value)];
  });
  return Object.fromEntries(fields) as GameLog;
}

function entriesFrom(value: Record<string, unknown>): Entry[] {
  if (value.v !== GAME_LOGS_VERSION || !Array.isArray(value.games)) return [];
  return value.games.flatMap((entry: unknown): Entry[] =>
    isRecord(entry) && typeof entry.key === "string" && isRecord(entry.log)
      ? [{ key: entry.key, log: parseLog(entry.log) }]
      : [],
  );
}

/** Least recently written first; null when storage cannot be read. */
function load(): Entry[] | null {
  const raw = getStoredRaw(GAME_LOGS_KEY);
  return raw === undefined ? null : parseStoredJson(raw, entriesFrom, () => []);
}

/** False when storage refused the write. */
function save(entries: readonly Entry[]): boolean {
  const games = entries.map(({ key, log }) => ({ key, log: { ...log, attackers: {} } }));
  return setStored(GAME_LOGS_KEY, JSON.stringify({ v: GAME_LOGS_VERSION, games }));
}

/** The log held for `key`, or null. */
export function readGameLog(key: string): GameLog | null {
  return load()?.find((entry) => entry.key === key)?.log ?? null;
}

/**
 * Keeps `log` for `key` as the newest entry, dropping the oldest past `GAME_LOGS_MAX`. With `add` false it only
 * replaces an entry still held, so a game already counted is not put back. False when storage refused.
 */
export function keepGameLog(key: string, log: GameLog, add: boolean): boolean {
  const entries = load();
  if (entries === null) return false;
  const rest = entries.filter((entry) => entry.key !== key);
  if (!add && rest.length === entries.length) return true;
  return save([...rest, { key, log }].slice(-GAME_LOGS_MAX));
}

/** Removes `key`'s entry: `taken` once it is gone, `absent` when none was held, `refused` when storage would not say. */
export function takeGameLog(key: string): "taken" | "absent" | "refused" {
  const entries = load();
  if (entries === null) return "refused";
  const rest = entries.filter((entry) => entry.key !== key);
  if (rest.length === entries.length) return "absent";
  return save(rest) ? "taken" : "refused";
}
