// One on/off choice a page keeps on this device under a localStorage key of its own ("1" or "0", off when it keeps
// nothing), the Almanac's Show card text (R3838000) and Show Infinite Assault (R8851002). R6984000: a choice storage
// refused holds for the page, and `useKeptNotice` says so beside the switch.

import { useState } from "react";

import { getStoredRaw, setStored } from "../net/storage.ts";

export type DeviceFlag = {
  read: () => boolean;
  /** Keeps the choice on the device (in memory where it cannot), remembering a refusal. */
  write: (next: boolean) => void;
  subscribe: (listener: () => void) => () => void;
  /** Whether the device refused to keep the in-memory choice. Reading heals a refused write storage has since replaced. */
  isUnsaved: () => boolean;
  /** Keeps the refused choice again, never a reset to off; true once storage kept it. */
  retryPersist: () => boolean;
  /** Test seam: drops a refused write and the listeners, so the next read reloads storage. */
  resetForTests: () => void;
};

export function createDeviceFlag(storageKey: string): DeviceFlag {
  /** The choice storage refused, with what storage held then (`undefined` when it could not be read at all). */
  let fallback: { value: boolean; raw: string | null | undefined } | null = null;
  const listeners = new Set<() => void>();

  function notify(): void {
    for (const listener of [...listeners]) listener();
  }

  function onStorage(event: StorageEvent): void {
    // A null key is another tab's `localStorage.clear()`; any other key is not ours.
    if (typeof event.key === "string" && event.key !== storageKey) return;
    notify();
  }

  function read(): boolean {
    const raw = getStoredRaw(storageKey);
    if (fallback !== null) {
      // A refused write holds for the page until storage holds something else.
      if (raw === undefined || raw === fallback.raw) return fallback.value;
      fallback = null;
    }
    return raw === "1";
  }

  function isUnsaved(): boolean {
    read();
    return fallback !== null;
  }

  return {
    read,
    write(next) {
      fallback = setStored(storageKey, next ? "1" : "0") ? null : { value: next, raw: getStoredRaw(storageKey) };
      notify();
    },
    subscribe(listener) {
      listeners.add(listener);
      // The DOM keeps one listener however many subscribe; it goes when the last one leaves.
      window.addEventListener("storage", onStorage);
      return () => {
        listeners.delete(listener);
        if (listeners.size === 0) window.removeEventListener("storage", onStorage);
      };
    },
    isUnsaved,
    retryPersist() {
      if (!isUnsaved() || fallback === null) return true;
      if (setStored(storageKey, fallback.value ? "1" : "0")) fallback = null;
      notify();
      return fallback === null;
    },
    resetForTests() {
      fallback = null;
      listeners.clear();
      window.removeEventListener("storage", onStorage);
    },
  };
}

/** The page's choice, read once as it opens, and its toggle. */
export function useDeviceFlag(flag: DeviceFlag): { shown: boolean; toggle: () => void } {
  const [shown, setShown] = useState(flag.read);
  return {
    shown,
    toggle: () => {
      const next = !shown;
      // R6984000: the refusal is remembered, so the button that was pressed can say so.
      flag.write(next);
      setShown(next);
    },
  };
}
