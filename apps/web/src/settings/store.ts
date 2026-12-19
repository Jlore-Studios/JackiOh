// Client-side preferences (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S8, B19–B22); they never enforce rules (rule 7). Storage is
// untrusted, so failed access uses in-memory or default settings.

import { useSyncExternalStore } from "react";
import { isRecord } from "../wire/json.ts";
import { parseStoredJson, readStoredJson, setStored } from "../net/storage.ts";

export type Settings = {
  dragToPlay: boolean;
  confirmEndTurn: boolean;
  /** R82/R345: auto-ends only when ending is left. */
  autoEndTurn: boolean;
  hoverPreviews: boolean;
  /** R2102000 (R2291000) */
  lethalHint: boolean;
  /** R3477000: while an attack is aimed, each legal target shows the engine's forecast of it. */
  attackOutcomes: boolean;
  reduceMotion: boolean;
  /** R5128000: the effects layer at intensity off and Big moments off, the ambient layers undrawn; motion stays. */
  lowGraphics: boolean;
  /** R644 (§5): kept per device. */
  muteOpponentEmotes: boolean;
  /** R2990004 */
  muteSpectatorEmotes: boolean;
  /**
   * R7862003: the unranked queue may pair this account with a player's bot; off by default. The server reads
   * it from the account's copy of this group (`gameplay.matchPlayerBots`), so it is never device-only.
   */
  matchPlayerBots: boolean;
};

export type SettingKey = keyof Settings;

export const SETTINGS_STORAGE_KEY = "jackioh.settings";

export const DEFAULT_SETTINGS: Readonly<Settings> = Object.freeze({
  dragToPlay: true,
  confirmEndTurn: false,
  autoEndTurn: true,
  hoverPreviews: true,
  lethalHint: true,
  attackOutcomes: true,
  reduceMotion: false,
  lowGraphics: false,
  muteOpponentEmotes: false,
  muteSpectatorEmotes: false,
  matchPlayerBots: false,
});

/** The kept keys, in storage order; any other (an older device's `publicStats`) is dropped (R2000000). */
const SETTING_KEYS: readonly SettingKey[] = [
  "dragToPlay",
  "confirmEndTurn",
  "autoEndTurn",
  "hoverPreviews",
  "lethalHint",
  "attackOutcomes",
  "reduceMotion",
  "lowGraphics",
  "muteOpponentEmotes",
  "muteSpectatorEmotes",
  "matchPlayerBots",
];

const REDUCE_MOTION_ATTRIBUTE = "data-reduce-motion";

/** R5128000: index.css, table.css and portrait.css read this attribute. */
export const LOW_GRAPHICS_ATTRIBUTE = "data-low-graphics";

let snapshot: Settings | null = null;

const subscriptions = new Set<() => void>();
/**
 * R6984000: listeners of the kept/refused state alone. A retry that keeps the value tells these
 * and not `subscriptions`, which the account sync (R633, R634) reads as a new player change.
 */
const unsavedSubscriptions = new Set<() => void>();

export function parseSettings(raw: unknown): Settings {
  if (typeof raw === "string") return parseStoredJson(raw, pickSettings, () => ({ ...DEFAULT_SETTINGS }));
  try {
    return isRecord(raw) ? pickSettings(raw) : { ...DEFAULT_SETTINGS };
  } catch {
    // A record whose field throws on read takes every default.
    return { ...DEFAULT_SETTINGS };
  }
}

function pickSettings(value: Record<string, unknown>): Settings {
  const next: Settings = { ...DEFAULT_SETTINGS };
  for (const key of SETTING_KEYS) {
    const candidate = value[key];
    if (typeof candidate === "boolean") next[key] = candidate;
  }
  return next;
}

function loadStored(): Settings {
  return Object.freeze(readStoredJson(SETTINGS_STORAGE_KEY, pickSettings, () => ({ ...DEFAULT_SETTINGS })));
}

/**
 * R6984000: whether the last persist was refused, so the settings in memory are newer than
 * storage's. A kept persist, and a storage event replacing the snapshot, clears it.
 */
let unsaved = false;

function persist(settings: Settings): boolean {
  const kept = setStored(SETTINGS_STORAGE_KEY, JSON.stringify(settings));
  unsaved = !kept;
  return kept;
}

function applyToDocument(settings: Settings): void {
  const root = document.documentElement;
  if (settings.reduceMotion) root.setAttribute(REDUCE_MOTION_ATTRIBUTE, "true");
  else root.removeAttribute(REDUCE_MOTION_ATTRIBUTE);
  if (settings.lowGraphics) root.setAttribute(LOW_GRAPHICS_ATTRIBUTE, "true");
  else root.removeAttribute(LOW_GRAPHICS_ATTRIBUTE);
}

function sameSettings(a: Settings, b: Settings): boolean {
  return SETTING_KEYS.every((key) => a[key] === b[key]);
}

function notify(): void {
  for (const subscription of [...subscriptions]) subscription();
}

function notifyUnsaved(): void {
  for (const subscription of [...unsavedSubscriptions]) subscription();
}

/** Keeps identity when unchanged (no useSyncExternalStore re-render); always notifies writes. */
function commit(next: Settings): Settings {
  const current = readSettings();
  const settled = sameSettings(current, next) ? current : Object.freeze({ ...next });
  snapshot = settled;
  persist(settled);
  applyToDocument(settled);
  notify();
  notifyUnsaved();
  return settled;
}

export function readSettings(): Settings {
  if (snapshot === null) {
    snapshot = loadStored();
    applyToDocument(snapshot);
  }
  return snapshot;
}

export function writeSettings(patch: Partial<Settings>): Settings {
  const next: Settings = { ...readSettings() };
  for (const key of SETTING_KEYS) {
    const value: unknown = patch[key];
    if (typeof value === "boolean") next[key] = value;
  }
  return commit(next);
}

export function resetSettings(): Settings {
  return commit({ ...DEFAULT_SETTINGS });
}

function onStorage(event: StorageEvent): void {
  if (typeof event.key === "string" && event.key !== SETTINGS_STORAGE_KEY) return;
  const next =
    typeof event.newValue === "string" ? Object.freeze(parseSettings(event.newValue)) : loadStored();
  const current = snapshot;
  const settled = current !== null && sameSettings(current, next) ? current : next;
  snapshot = settled;
  // R6984000: storage holds something else now, so nothing this page wrote is owed to it.
  unsaved = false;
  applyToDocument(settled);
  notify();
  notifyUnsaved();
}

export function subscribeSettings(listener: () => void): () => void {
  const subscription = (): void => {
    listener();
  };
  subscriptions.add(subscription);
  window.addEventListener("storage", onStorage);
  return () => {
    subscriptions.delete(subscription);
    if (subscriptions.size === 0 && unsavedSubscriptions.size === 0) {
      window.removeEventListener("storage", onStorage);
    }
  };
}

/**
 * R6984000: calls `listener` after every write, storage event and retry, for the kept/refused
 * state alone: a retry reaches these and never `subscribeSettings`' listeners.
 */
export function subscribeSettingsUnsaved(listener: () => void): () => void {
  const subscription = (): void => {
    listener();
  };
  unsavedSubscriptions.add(subscription);
  window.addEventListener("storage", onStorage);
  return () => {
    unsavedSubscriptions.delete(subscription);
    if (subscriptions.size === 0 && unsavedSubscriptions.size === 0) {
      window.removeEventListener("storage", onStorage);
    }
  };
}

export function useSettings(): Settings {
  return useSyncExternalStore(subscribeSettings, readSettings, readSettings);
}

export function useSetting<K extends SettingKey>(key: K): Settings[K] {
  const read = (): Settings[K] => readSettings()[key];
  return useSyncExternalStore(subscribeSettings, read, read);
}

/** R6984000: whether the device refused to keep the in-memory settings. */
export function isSettingsUnsaved(): boolean {
  return unsaved;
}

/**
 * R6984000: keeps the in-memory settings again; true when storage kept them, so a refused
 * write's Try again clears the notice, and false with storage still refusing.
 */
export function retrySettingsPersist(): boolean {
  const before = unsaved;
  persist(readSettings());
  if (unsaved !== before) notifyUnsaved();
  return !unsaved;
}

export function __resetSettingsForTests(): void {
  snapshot = null;
  unsaved = false;
  document.documentElement.removeAttribute(REDUCE_MOTION_ATTRIBUTE);
  document.documentElement.removeAttribute(LOW_GRAPHICS_ATTRIBUTE);
}
