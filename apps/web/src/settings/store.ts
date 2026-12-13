// Client-side preferences (https://github.com/Jlore-Studios/JackiOh/blob/593066692e79d8799c13ebaf96038ea151749896/docs/polish/7-mobile-ux.md S8, B19–B22); they never enforce rules (CLAUDE.md rule 7).
// Storage is untrusted, so failed access uses in-memory or default settings.

import { useSyncExternalStore } from "react";
import { isRecord } from "../wire/json.ts";
import { getStored, setStored } from "../net/storage.ts";

export type Settings = {
  dragToPlay: boolean;
  /** Off: e2e specs end turns with one click. */
  confirmEndTurn: boolean;
  /** R82/R345: auto-ends only when ending is left. */
  autoEndTurn: boolean;
  hoverPreviews: boolean;
  /** R2102000: the lethal hint against the practice AI (R2291000). */
  lethalHint: boolean;
  /** R3477000: while an attack is aimed, each legal target shows the engine's forecast of it. */
  attackOutcomes: boolean;
  reduceMotion: boolean;
  /** R5128000: the effects layer at intensity off and Big moments off, and the ambient layers undrawn; motion stays. */
  lowGraphics: boolean;
  /** R644 (§5): kept per device. */
  muteOpponentEmotes: boolean;
  /** R2990004: every match's sideline strip is muted from its start. */
  muteSpectatorEmotes: boolean;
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
];

/** B22: settings.css maps this attribute to the reduced-motion scale. */
const REDUCE_MOTION_ATTRIBUTE = "data-reduce-motion";

/** R5128000: index.css, table.css and portrait.css read this attribute for Low graphics. */
export const LOW_GRAPHICS_ATTRIBUTE = "data-low-graphics";

let snapshot: Settings | null = null;

const subscriptions = new Set<() => void>();
/**
 * R6984000: listeners of the kept/refused state alone. A retry that keeps the value tells these
 * and not `subscriptions`, which the account sync (R633, R634) reads as a new player change.
 */
const unsavedSubscriptions = new Set<() => void>();

/** Invalid values take their default (text that is not JSON among them); never throws. */
export function parseSettings(raw: unknown): Settings {
  const next: Settings = { ...DEFAULT_SETTINGS };
  try {
    const value: unknown = typeof raw === "string" ? JSON.parse(raw) : raw;
    if (!isRecord(value)) return next;
    for (const key of SETTING_KEYS) {
      const candidate = value[key];
      if (typeof candidate === "boolean") next[key] = candidate;
    }
    return next;
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

/** Neither step throws: `getStored` answers null for storage it cannot read, the defaults' input. */
function loadStored(): Settings {
  return Object.freeze(parseSettings(getStored(SETTINGS_STORAGE_KEY)));
}

/**
 * R6984000: whether the last persist was refused, so the settings in memory are newer than
 * storage's. A kept persist, and a storage event replacing the snapshot, clears it.
 */
let unsaved = false;

function persist(settings: Settings): boolean {
  // Storage that fails leaves the in-memory settings.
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

/** Preserve identity when unchanged to avoid a useSyncExternalStore re-render; always notify writes. */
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
  // The DOM adds one listener once, however many subscribe.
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

/** R6984000: re-renders when the kept/refused state changes. */
export function useSettingsUnsaved(): boolean {
  return useSyncExternalStore(subscribeSettingsUnsaved, isSettingsUnsaved, isSettingsUnsaved);
}

export function __resetSettingsForTests(): void {
  snapshot = null;
  unsaved = false;
  document.documentElement.removeAttribute(REDUCE_MOTION_ATTRIBUTE);
  document.documentElement.removeAttribute(LOW_GRAPHICS_ATTRIBUTE);
}
