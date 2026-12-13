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
