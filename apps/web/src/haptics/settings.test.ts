// R669: the vibration switch store, and R6984000: a refused write says so with Try again.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  DEFAULT_HAPTICS_SETTINGS,
  HAPTICS_SETTINGS_KEY,
  isHapticsSettingsUnsaved,
  parseHapticsSettings,
  readHapticsSettings,
  resetHapticsSettingsForTests,
  retryHapticsSettingsPersist,
  subscribeHapticsSettings,
  writeHapticsSettings,
} from "./settings.ts";

beforeEach(() => {
  window.localStorage.clear();
  resetHapticsSettingsForTests();
});

afterEach(() => {
  window.localStorage.clear();
  resetHapticsSettingsForTests();
});

describe("R669 the haptics settings", () => {
  it("R669 the key is jackioh.haptics.v1 and vibration is on by default", () => {
    expect(HAPTICS_SETTINGS_KEY).toBe("jackioh.haptics.v1");
    expect(DEFAULT_HAPTICS_SETTINGS).toEqual({ vibration: true });
    expect(readHapticsSettings()).toEqual({ vibration: true });
  });

  it("R669 a stored choice reads back, and a mistyped one takes the default", () => {
    window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
    resetHapticsSettingsForTests();
    expect(readHapticsSettings().vibration).toBe(false);
    window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: "yes" }));
    resetHapticsSettingsForTests();
    expect(readHapticsSettings().vibration).toBe(true);
  });

  it("R669 writing flips the switch and keeps it under the key", () => {
    expect(writeHapticsSettings({ vibration: false }).vibration).toBe(false);
    expect(readHapticsSettings().vibration).toBe(false);
    expect(JSON.parse(window.localStorage.getItem(HAPTICS_SETTINGS_KEY) ?? "null")).toEqual({ vibration: false });
  });

  it("R669 parseHapticsSettings is total: anything but a boolean vibration takes the default", () => {
    expect(parseHapticsSettings(null)).toEqual({ vibration: true });
    expect(parseHapticsSettings({ vibration: false })).toEqual({ vibration: false });
    expect(parseHapticsSettings({ vibration: 0 })).toEqual({ vibration: true });
  });
});

describe("R6984000 a preference the device refused to keep", () => {
  function breakWrites(): { restore: () => void } {
    const spy = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    return {
      restore: () => {
        spy.mockRestore();
      },
    };
  }

  it("R6984000 a refused write holds the choice in memory and says so, and Try again keeps it across reload", () => {
    const storage = breakWrites();
    try {
      expect(writeHapticsSettings({ vibration: false }).vibration).toBe(false);
      expect(readHapticsSettings().vibration).toBe(false);
      expect(isHapticsSettingsUnsaved()).toBe(true);
      expect(window.localStorage.getItem(HAPTICS_SETTINGS_KEY)).toBeNull();
    } finally {
      storage.restore();
    }
    expect(retryHapticsSettingsPersist()).toBe(true);
    expect(isHapticsSettingsUnsaved()).toBe(false);
    expect(JSON.parse(window.localStorage.getItem(HAPTICS_SETTINGS_KEY) ?? "null")).toEqual({ vibration: false });
  });

  it("R6984000 Try again with storage still refusing keeps the refusal", () => {
    const storage = breakWrites();
    try {
      writeHapticsSettings({ vibration: false });
      expect(retryHapticsSettingsPersist()).toBe(false);
      expect(isHapticsSettingsUnsaved()).toBe(true);
      expect(readHapticsSettings().vibration).toBe(false);
    } finally {
      storage.restore();
    }
  });

  it("R6984000 with storage working no write ever says it was refused", () => {
    writeHapticsSettings({ vibration: false });
    expect(isHapticsSettingsUnsaved()).toBe(false);
    expect(retryHapticsSettingsPersist()).toBe(true);
    expect(isHapticsSettingsUnsaved()).toBe(false);
  });
});

describe("R6984000 another tab's storage events", () => {
  /** Another tab's write, as the browser tells this one: storage already holds the new value. */
  function storageEvent(key: string | null): void {
    window.dispatchEvent(new StorageEvent("storage", { key }));
  }

  it("R6984000 another tab's vibration change updates the cache and tells subscribers", () => {
    expect(readHapticsSettings().vibration).toBe(true);
    const listener = vi.fn<() => void>();
    const stop = subscribeHapticsSettings(listener);
    try {
      window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
      storageEvent(HAPTICS_SETTINGS_KEY);
      expect(listener).toHaveBeenCalledTimes(1);
      expect(readHapticsSettings().vibration).toBe(false);
    } finally {
      stop();
    }
  });

  it("R6984000 an unrelated key's storage event changes nothing and tells no one", () => {
    expect(readHapticsSettings().vibration).toBe(true);
    const listener = vi.fn<() => void>();
    const stop = subscribeHapticsSettings(listener);
    try {
      window.localStorage.setItem("jackioh.other", "nope");
      storageEvent("jackioh.other");
      expect(listener).not.toHaveBeenCalled();
      expect(readHapticsSettings().vibration).toBe(true);
    } finally {
      stop();
    }
  });

  it("R6984000 a null-key storage event (another tab's clear) re-reads the defaults", () => {
    window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
    expect(readHapticsSettings().vibration).toBe(false);
    const listener = vi.fn<() => void>();
    const stop = subscribeHapticsSettings(listener);
    try {
      window.localStorage.clear();
      storageEvent(null);
      expect(listener).toHaveBeenCalledTimes(1);
      expect(readHapticsSettings()).toEqual({ vibration: true });
    } finally {
      stop();
    }
  });

  it("R6984000 a storage event for the same value clears a refused write's unsaved flag and still tells subscribers", () => {
    const storage = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const listener = vi.fn<() => void>();
    const stop = subscribeHapticsSettings(listener);
    try {
      writeHapticsSettings({ vibration: false });
      expect(isHapticsSettingsUnsaved()).toBe(true);
      const calls = listener.mock.calls.length;
      // Storage works again, and another tab kept the same value this page could not.
      storage.mockRestore();
      window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
      storageEvent(HAPTICS_SETTINGS_KEY);
      expect(listener.mock.calls.length).toBe(calls + 1);
      expect(isHapticsSettingsUnsaved()).toBe(false);
      expect(readHapticsSettings().vibration).toBe(false);
    } finally {
      stop();
      storage.mockRestore();
    }
  });

  it("R6984000 another tab's change reaches a page with no subscriber", () => {
    expect(readHapticsSettings().vibration).toBe(true);
    window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
    storageEvent(HAPTICS_SETTINGS_KEY);
    expect(readHapticsSettings().vibration).toBe(false);
  });

  it("R6984000 the listener survives the panel closing", () => {
    const listener = vi.fn<() => void>();
    subscribeHapticsSettings(listener)();
    expect(readHapticsSettings().vibration).toBe(true);
    window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
    storageEvent(HAPTICS_SETTINGS_KEY);
    expect(listener).not.toHaveBeenCalled();
    expect(readHapticsSettings().vibration).toBe(false);
  });

  it("R6984000 the storage listener stays when the last subscriber leaves, and the test seam removes it", () => {
    const remove = vi.spyOn(window, "removeEventListener");
    const first = vi.fn<() => void>();
    const second = vi.fn<() => void>();
    try {
      const stopFirst = subscribeHapticsSettings(first);
      const stopSecond = subscribeHapticsSettings(second);
      stopFirst();
      window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
      storageEvent(HAPTICS_SETTINGS_KEY);
      expect(second).toHaveBeenCalledTimes(1);
      expect(first).not.toHaveBeenCalled();
      stopSecond();
      expect(remove).not.toHaveBeenCalledWith("storage", expect.any(Function));
      const calls = second.mock.calls.length;
      window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: true }));
      storageEvent(HAPTICS_SETTINGS_KEY);
      expect(second).toHaveBeenCalledTimes(calls);
      expect(readHapticsSettings().vibration).toBe(true);

      // The test seam drops the window listener too, so one run's subscription never hears the next run's event.
      const third = vi.fn<() => void>();
      subscribeHapticsSettings(third);
      resetHapticsSettingsForTests();
      expect(remove).toHaveBeenCalledWith("storage", expect.any(Function));
      window.localStorage.setItem(HAPTICS_SETTINGS_KEY, JSON.stringify({ vibration: false }));
      storageEvent(HAPTICS_SETTINGS_KEY);
      expect(third).not.toHaveBeenCalled();
    } finally {
      remove.mockRestore();
    }
  });
});
