// The vibration switch (R669, issue #259), in this browser's `localStorage` only; nothing here throws.

import { useSyncExternalStore } from "react";
import { readStoredJson, setStored } from "../net/storage.ts";
import { isRecord } from "../wire/json.ts";

export type HapticsSettings = { vibration: boolean };

export const HAPTICS_SETTINGS_KEY = "jackioh.haptics.v1";

export const DEFAULT_HAPTICS_SETTINGS: Readonly<HapticsSettings> = Object.freeze({ vibration: true });

/** A missing or mistyped value is its default. */
export function parseHapticsSettings(raw: unknown): HapticsSettings {
  if (!isRecord(raw)) return { ...DEFAULT_HAPTICS_SETTINGS };
  const vibration = raw.vibration;
  return { vibration: typeof vibration === "boolean" ? vibration : DEFAULT_HAPTICS_SETTINGS.vibration };
}

function load(): HapticsSettings {
  return readStoredJson(HAPTICS_SETTINGS_KEY, parseHapticsSettings, () => ({ ...DEFAULT_HAPTICS_SETTINGS }));
}

let current: HapticsSettings | null = null;
/**
 * R6984000: whether the last persist was refused, so the settings in memory are newer than
 * storage's. A kept persist clears it.
 */
let unsaved = false;
const listeners = new Set<() => void>();

/**
 * R6984000: another tab's write reaches this page for as long as the cache can be read, not only while the
 * settings panel is open: a buzz reads the cache with no subscriber. The DOM keeps one listener however
 * often this is called; only the test seam removes it.
 */
function listen(): void {
  if (typeof window !== "undefined") window.addEventListener("storage", onStorage);
}

export function readHapticsSettings(): HapticsSettings {
  if (current === null) {
    listen();
    current = load();
  }
  return current;
}

export function writeHapticsSettings(patch: Partial<HapticsSettings>): HapticsSettings {
  const next = parseHapticsSettings({ ...readHapticsSettings(), ...patch });
  current = next;
  // Quota, private mode or blocked storage: it still holds in memory. R6984000: the refusal is remembered, so the
  // switch that was flipped can say so.
  unsaved = !setStored(HAPTICS_SETTINGS_KEY, JSON.stringify(next));
  for (const listener of [...listeners]) listener();
  return next;
}

/** R6984000: whether the device refused to keep the in-memory settings. */
export function isHapticsSettingsUnsaved(): boolean {
  return unsaved;
}

/**
 * R6984000: keeps the in-memory settings again; true when storage kept them, so a refused
 * write's Try again clears the notice, and false with storage still refusing.
 */
export function retryHapticsSettingsPersist(): boolean {
  const before = unsaved;
  unsaved = !setStored(HAPTICS_SETTINGS_KEY, JSON.stringify(readHapticsSettings()));
  if (unsaved !== before) {
    for (const listener of [...listeners]) listener();
  }
  return !unsaved;
}

function onStorage(event: StorageEvent): void {
  // A null key is another tab's `localStorage.clear()`; any other key is not ours.
  if (typeof event.key === "string" && event.key !== HAPTICS_SETTINGS_KEY) return;
  const before = current;
  const wasUnsaved = unsaved;
  // R6984000: a state-replacing event means nothing this page wrote is owed to storage.
  current = null;
  unsaved = false;
  const next = readHapticsSettings();
  // `useSyncExternalStore` compares by identity and every load makes a fresh object, so an
  // unchanged value with nothing owed tells no one; a flipped refusal always tells them.
  if (!wasUnsaved && before !== null && next.vibration === before.vibration) return;
  for (const listener of [...listeners]) listener();
}

export function subscribeHapticsSettings(listener: () => void): () => void {
  listeners.add(listener);
  listen();
  return () => {
    listeners.delete(listener);
  };
}

export function useHapticsSettings(): HapticsSettings {
  return useSyncExternalStore(subscribeHapticsSettings, readHapticsSettings, readHapticsSettings);
}

/** Test seam: the next read reloads storage. */
export function resetHapticsSettingsForTests(): void {
  current = null;
  unsaved = false;
  listeners.clear();
  if (typeof window !== "undefined") window.removeEventListener("storage", onStorage);
}
