// The vibration switch (R669, issue #259), in this browser's `localStorage` only; nothing here throws.

import { useSyncExternalStore } from "react";
import { getStored, setStored } from "../net/storage.ts";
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
  try {
    const text = getStored(HAPTICS_SETTINGS_KEY);
    return text === null ? { ...DEFAULT_HAPTICS_SETTINGS } : parseHapticsSettings(JSON.parse(text));
  } catch {
    return { ...DEFAULT_HAPTICS_SETTINGS };
  }
}

let current: HapticsSettings | null = null;
const listeners = new Set<() => void>();

export function readHapticsSettings(): HapticsSettings {
  current ??= load();
  return current;
}

export function writeHapticsSettings(patch: Partial<HapticsSettings>): HapticsSettings {
  const next = parseHapticsSettings({ ...readHapticsSettings(), ...patch });
  current = next;
  // Quota, private mode or blocked storage: it still holds in memory.
  setStored(HAPTICS_SETTINGS_KEY, JSON.stringify(next));
  for (const listener of [...listeners]) listener();
  return next;
}

export function subscribeHapticsSettings(listener: () => void): () => void {
  listeners.add(listener);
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
  listeners.clear();
}
