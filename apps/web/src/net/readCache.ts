// The menus' kept answers (#2125, R2125000), in tab memory, drawn at once while the screen reads again;
// a failed read keeps them, so errors show only on a first visit (R2115000). Keyed by path and the token's
// `sub` (a renewal keeps it). Never a match's, series', room's, watch's or replay's reads. R2630000: the
// gate's answer too. R3206000: an entry younger than `READ_CACHE_FRESH_MS` replaces the read.
// Rule 7: only this account's own answers; nothing predicts or reveals game state.

import { tokenClaim } from "../auth/claims.ts";

/** The most answers kept; oldest goes first. */
export const READ_CACHE_MAX_ENTRIES = 64;

/**
 * R3206000: the client's own number (rule 9), in #3206's 30 to 60 s: screen moves stop re-reading, and
 * changes elsewhere show within a minute. The server refuses what a stale view asks for.
 */
export const READ_CACHE_FRESH_MS = 45_000;

const PUBLIC = "";

type Entry = { value: unknown; at: number };

let owner: string | null = null;
const entries = new Map<string, Entry>();

/**
 * R4568000: listeners per path string as passed, not per account (each re-reads its own token's entry).
 * Cache writes run in callbacks or handlers, never during render.
 */
const keptListeners = new Map<string, Set<() => void>>();

/** R4568000: hears changes to `path`'s kept answer (never `expireRead`). Returns the unsubscribe. */
export function subscribeKept(path: string, listener: () => void): () => void {
  let listeners = keptListeners.get(path);
  if (listeners === undefined) {
    listeners = new Set();
    keptListeners.set(path, listeners);
  }
  listeners.add(listener);
  return () => {
    const current = keptListeners.get(path);
    if (current === undefined) return;
    current.delete(listener);
    if (current.size === 0) keptListeners.delete(path);
  };
}

/** R4568000: a snapshot of the listeners, once. */
function notifyKept(path: string): void {
  const listeners = keptListeners.get(path);
  if (listeners === undefined) return;
  for (const listener of [...listeners]) listener();
}

/**
 * R3206000: counts writes, so a read that straddles one is not kept. Heartbeats and chat do not count:
 * the landing sends one as it mounts, so no read would ever be kept.
 */
let epoch = 0;

export function writeEpoch(): number {
  return epoch;
}

/**
 * A spend settled, or the social socket said the server changed something (R6015000): reads out before it
 * may predate it.
 */
export function noteWrite(): void {
  epoch += 1;
}

function accountOf(token: string | null): string {
  return token === null ? PUBLIC : (tokenClaim(token, "sub") ?? token);
}

function entryOf(token: string | null, path: string): Entry | undefined {
  const account = accountOf(token);
  if (account !== PUBLIC && account !== owner) return undefined;
  return entries.get(`${account}\n${path}`);
}

/** `token` null for a public read; any age. */
export function cachedRead<T>(token: string | null, path: string): T | undefined {
  return entryOf(token, path)?.value as T | undefined;
}

/** R3206000: `cachedRead`, fresh only. */
export function freshRead<T>(token: string | null, path: string): T | undefined {
  const entry = entryOf(token, path);
  if (entry === undefined) return undefined;
  const age = Date.now() - entry.at;
  return age >= 0 && age < READ_CACHE_FRESH_MS ? (entry.value as T) : undefined;
}

function store(token: string | null, path: string, value: unknown, at: number): void {
  const account = accountOf(token);
  if (account !== PUBLIC && account !== owner) {
    entries.clear();
    owner = account;
  }
  const key = `${account}\n${path}`;
  entries.delete(key);
  entries.set(key, { value, at });
  if (entries.size > READ_CACHE_MAX_ENTRIES) {
    const oldest = entries.keys().next().value;
    if (oldest !== undefined) entries.delete(oldest);
  }
}

/** A write's answer, fresh from now; other accounts' answers go. R3206000: counts as a write. */
export function rememberRead(token: string | null, path: string, value: unknown): void {
  epoch += 1;
  store(token, path, value, Date.now());
  notifyKept(path);
}

/** R3206000: a read's answer, fresh from now. Not a write. */
export function keepRead(token: string | null, path: string, value: unknown): void {
  store(token, path, value, Date.now());
  notifyKept(path);
}

/** Folds a write's answer in, keeping its age. */
export function updateCachedRead<T>(token: string | null, path: string, update: (before: T) => T): void {
  const before = entryOf(token, path);
  if (before === undefined) return;
  epoch += 1;
  // Never fresher than the read that made it.
  const key = `${accountOf(token)}\n${path}`;
  entries.delete(key);
  entries.set(key, { value: update(before.value as T), at: before.at });
  notifyKept(path);
}

/** Drops `token`'s account's kept answer for `path` (R2630000: the gate's, when the account changes). */
export function forgetRead(token: string | null, path: string): void {
  epoch += 1;
  entries.delete(`${accountOf(token)}\n${path}`);
  // R4568000: heard, but the hook leaves what is drawn alone.
  notifyKept(path);
}

/** R3206000: still shown, never used in place of a read. */
export function expireRead(token: string | null, path: string): void {
  const entry = entryOf(token, path);
  if (entry !== undefined) entry.at = Number.NEGATIVE_INFINITY;
}

/** Sign-out (`net/session.ts`) and every test (`test/setup.ts`). */
export function clearReadCache(): void {
  epoch += 1;
  entries.clear();
  owner = null;
  // R4568000: every listener hears it; subscriptions stay.
  for (const path of [...keptListeners.keys()]) notifyKept(path);
}

export function __readCacheSizeForTests(): number {
  return entries.size;
}
