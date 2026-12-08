// R6063303: "Friends can see my dungeon runs", an account setting (the settings sync's `runs` group, R633),
// on until the player turns it off. Kept in this browser's `localStorage` as every synced store is, and
// carried to the account by `settings/groups.ts`; the server deletes the account's kept runs when a write
// leaves it off. A storage failure falls back to the default or the in-memory value; nothing here throws.

import { useSyncExternalStore } from "react";

import { getStored, setStored } from "../net/storage.ts";
import { isRecord } from "../wire/json.ts";

export type RunSharing = { shareWithFriends: boolean };

/** The account group's id and its key, as the server reads them (`runs::RUN_SHARING_GROUP`, `RUN_SHARING_KEY`). */
export const RUN_SHARING_GROUP = "runs";

export const RUN_SHARING_KEY = "jackioh.runSharing.v1";

export const DEFAULT_RUN_SHARING: Readonly<RunSharing> = Object.freeze({ shareWithFriends: true });

/** R6063303: anything but `false` is on, as the server reads it. */
export function parseRunSharing(raw: unknown): RunSharing {
  if (!isRecord(raw)) return { ...DEFAULT_RUN_SHARING };
  return { shareWithFriends: raw.shareWithFriends !== false };
}

function load(): RunSharing {
  try {
    const text = getStored(RUN_SHARING_KEY);
    return text === null ? { ...DEFAULT_RUN_SHARING } : parseRunSharing(JSON.parse(text));
  } catch {
    return { ...DEFAULT_RUN_SHARING };
  }
}

let current: RunSharing | null = null;
const listeners = new Set<() => void>();

/** The current value, loaded from storage on first read. */
export function readRunSharing(): RunSharing {
  current ??= load();
  return current;
}

export function writeRunSharing(patch: Partial<RunSharing>): RunSharing {
  const next = parseRunSharing({ ...readRunSharing(), ...patch });
  current = next;
  // Quota, private mode or blocked storage: the switch still holds in memory for this page.
  setStored(RUN_SHARING_KEY, JSON.stringify(next));
  for (const listener of [...listeners]) listener();
  return next;
}

export function subscribeRunSharing(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** The current setting; re-renders on every write. */
export function useRunSharing(): RunSharing {
  return useSyncExternalStore(subscribeRunSharing, readRunSharing, readRunSharing);
}

/** Test seam: drops the in-memory value and listeners so the next read reloads storage. */
export function resetRunSharingForTests(): void {
  current = null;
  listeners.clear();
}
