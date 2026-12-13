// The viewer's vibration switch (R669, issue #259), kept in this browser's `localStorage` only. The
// haptics player reads it at every buzz, so it applies at once. A storage failure falls back to the
// default or the in-memory value; nothing here throws.

import { useSyncExternalStore } from "react";
import { getStored, setStored } from "../net/storage.ts";
import { isRecord } from "../wire/json.ts";

export type HapticsSettings = { vibration: boolean };

export const HAPTICS_SETTINGS_KEY = "jackioh.haptics.v1";

export const DEFAULT_HAPTICS_SETTINGS: Readonly<HapticsSettings> = Object.freeze({ vibration: true });

/** Field by field: a missing or mistyped value is its default. */
export function parseHapticsSettings(raw: unknown): HapticsSettings {
  if (!isRecord(raw)) return { ...DEFAULT_HAPTICS_SETTINGS };
  const vibration = raw.vibration;
  return { vibration: typeof vibration === "boolean" ? vibration : DEFAULT_HAPTICS_SETTINGS.vibration };
}

function load(): HapticsSettings {
  try {
    const text = getStored(HAPTICS_SETTINGS_KEY);
    return text === null ? { ...DEFAULT_HAPTICS_SETTINGS } : parseHapticsSettings(JSON.parse(text));
  } catch {
    return { ...DEFAULT_HAPTICS_SETTINGS };
  }
}

let current: HapticsSettings | null = null;
/**
 * R6984000: whether the last persist was refused, so the settings in memory are newer than
 * storage's. A kept persist clears it.
 */
let unsaved = false;
const listeners = new Set<() => void>();

/** The current value, loaded from storage on first read. */
export function readHapticsSettings(): HapticsSettings {
  current ??= load();
  return current;
}

export function writeHapticsSettings(patch: Partial<HapticsSettings>): HapticsSettings {
  const next = parseHapticsSettings({ ...readHapticsSettings(), ...patch });
  current = next;
  // Quota, private mode or blocked storage: the switch still holds in memory for this page.
  // R6984000: the refusal is remembered, so the switch that was flipped can say so.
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

/** R6984000: re-renders when the kept/refused state changes. */
export function useHapticsSettingsUnsaved(): boolean {
  return useSyncExternalStore(subscribeHapticsSettings, isHapticsSettingsUnsaved, isHapticsSettingsUnsaved);
}

export function subscribeHapticsSettings(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** The current settings; re-renders on every write. */
export function useHapticsSettings(): HapticsSettings {
  return useSyncExternalStore(subscribeHapticsSettings, readHapticsSettings, readHapticsSettings);
}

/** Test seam: drops the in-memory value and listeners so the next read reloads storage. */
export function resetHapticsSettingsForTests(): void {
  current = null;
  unsaved = false;
  listeners.clear();
}
