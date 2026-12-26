// Polish 6, slice C: the card settings store (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, B28). A page load is tested on a
// freshly imported module (`vi.resetModules()`), so the answer does not depend on whether the store
// caches what it read; storage failures are a `Storage.prototype` stub that throws. This file is .ts,
// so the one component it renders is built with `createElement`.

import { act, cleanup, render, screen } from "@testing-library/react";
import { createElement, type ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  BOARD_NAMES_VALUES,
  CARD_SETTINGS_DEFAULTS,
  CARD_SETTINGS_FIELDS,
  CARD_SETTINGS_KEY,
  isBoardNamesOption,
  isCardSettingsUnsaved,
  readCardSettings,
  retryCardSettingsPersist,
  subscribeCardSettings,
  useCardSettings,
  writeCardSettings,
  type CardSettings,
} from "./settings.ts";

type SettingsModule = typeof import("./settings.ts");

/** A module instance that has never run, as on a fresh page load. */
async function freshSettings(): Promise<SettingsModule> {
  vi.resetModules();
  return import("./settings.ts");
}

function breakStorage(methods: readonly ("getItem" | "setItem")[]): void {
  for (const method of methods) {
    vi.spyOn(Storage.prototype, method).mockImplementation(() => {
      throw new Error(`storage ${method} is unavailable`);
    });
  }
}

function stored(): unknown {
  const raw = window.localStorage.getItem(CARD_SETTINGS_KEY);
  return raw === null ? null : (JSON.parse(raw) as unknown);
}

function Probe(): ReactElement {
  const settings = useCardSettings();
  return createElement(
    "output",
    { "data-testid": "probe" },
    `${String(settings.hoverPreviews)}|${String(settings.animatedFoil)}`,
  );
}

afterEach(() => {
  vi.restoreAllMocks();
  cleanup();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
  window.localStorage.clear();
});

describe("the contract (B28)", () => {
  it("B28 R2721000 settings live under jackioh.cards.settings.v1, every one on by default but rarityFoil and deviceTilt", () => {
    expect(CARD_SETTINGS_KEY).toBe("jackioh.cards.settings.v1");
    expect(CARD_SETTINGS_DEFAULTS).toEqual({ hoverPreviews: true, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 CARD_SETTINGS_FIELDS puts hoverPreviews under gameplay, and animatedFoil, fullArt (R1017001), opponentCosmetics (R1834004), setWatermarks (R2718000), rarityFoil (R2721000) and deviceTilt (R3344001) under visuals, each labeled", () => {
    const byKey = new Map(CARD_SETTINGS_FIELDS.map((field) => [field.key, field]));
    expect([...byKey.keys()].sort()).toEqual(["animatedFoil", "boardDefaultLooks", "boardNames", "deviceTilt", "fullArt", "hoverPreviews", "opponentCosmetics", "rarityFoil", "setWatermarks"]);
    expect(CARD_SETTINGS_FIELDS).toHaveLength(9);
    expect(byKey.get("hoverPreviews")?.section).toBe("gameplay");
    expect(byKey.get("animatedFoil")?.section).toBe("visuals");
    expect(byKey.get("boardNames")?.section).toBe("visuals");
    expect(byKey.get("fullArt")?.section).toBe("visuals");
    expect(byKey.get("opponentCosmetics")?.section).toBe("visuals");
    expect(byKey.get("setWatermarks")?.section).toBe("visuals");
    expect(byKey.get("rarityFoil")?.section).toBe("visuals");
    expect(byKey.get("deviceTilt")?.section).toBe("visuals");
    expect(byKey.get("deviceTilt")?.label).toBe("Tilt with my phone");
    expect(byKey.get("boardDefaultLooks")?.section).toBe("visuals");
    expect(byKey.get("boardDefaultLooks")?.label).toBe("Default looks on the board");
    for (const field of CARD_SETTINGS_FIELDS) {
      expect(field.label.trim().length, `${field.key} label`).toBeGreaterThan(0);
      expect(field.description.trim().length, `${field.key} description`).toBeGreaterThan(0);
    }
  });
});

describe("reading (B28)", () => {
  it("B28 an empty storage reads as the defaults", async () => {
    window.localStorage.clear();
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);
  });

  it("B28 a stored value is what a fresh page reads", async () => {
    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: false, animatedFoil: false }));
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: false, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 a missing key is filled from the defaults", async () => {
    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ animatedFoil: false }));
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 invalid JSON reads as the defaults", async () => {
    window.localStorage.setItem(CARD_SETTINGS_KEY, "{hoverPreviews: nope");
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);
  });

  it("B28 valid JSON that is not a settings object reads as the defaults", async () => {
    for (const raw of ["null", "[]", "[false, false]", "0", "false", '"off"']) {
      window.localStorage.setItem(CARD_SETTINGS_KEY, raw);
      const fresh = await freshSettings();
      expect(fresh.readCardSettings(), raw).toEqual(CARD_SETTINGS_DEFAULTS);
    }
  });

  it("B28 a key holding anything but a boolean is filled from the defaults, and the other key is kept", async () => {
    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: "no", animatedFoil: false }));
    let fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });

    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: false, animatedFoil: 0 }));
    fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: false, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });

    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: null, animatedFoil: "false" }));
    fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);
  });

  it("B28 a storage that throws on read gives the defaults, not an exception", async () => {
    breakStorage(["getItem"]);
    const fresh = await freshSettings();
    let read: CardSettings | undefined;
    expect(() => {
      read = fresh.readCardSettings();
    }).not.toThrow();
    expect(read).toEqual(CARD_SETTINGS_DEFAULTS);
  });

  it("card settings ignore proto keys (#4015)", async () => {
    window.localStorage.setItem(
      CARD_SETTINGS_KEY,
      `{"hoverPreviews":false,"__proto__":{"polluted":true},"constructor":{"prototype":{"polluted":true}}}`,
    );
    const fresh = await freshSettings();
    const read = fresh.readCardSettings();
    expect(read.hoverPreviews).toBe(false);
    expect(read).not.toHaveProperty("polluted");
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });

  it("B28 a value under any other key is not read", async () => {
    window.localStorage.setItem("jackioh.cards.settings.v0", JSON.stringify({ hoverPreviews: false, animatedFoil: false }));
    window.localStorage.setItem("jackioh.settings", JSON.stringify({ hoverPreviews: false, animatedFoil: false }));
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);
  });
});

describe("writing (B28)", () => {
  it("B28 writeCardSettings merges the patch, returns the whole settings, and stores them under the key", () => {
    const next = writeCardSettings({ animatedFoil: false });
    expect(next).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
    expect(readCardSettings()).toEqual(next);
    expect(stored()).toMatchObject({ animatedFoil: false });
  });

  it("B28 R1017001 a written fullArt is what the next page load reads, the other keys kept", async () => {
    writeCardSettings({ fullArt: false });
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: true, animatedFoil: true, fullArt: false, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("R2721000 a written rarityFoil is what the next page load reads, under the card settings key alone", async () => {
    writeCardSettings({ rarityFoil: true });
    expect(window.localStorage.length).toBe(1);
    expect(window.localStorage.key(0)).toBe(CARD_SETTINGS_KEY);
    const fresh = await freshSettings();
    expect(fresh.readCardSettings().rarityFoil).toBe(true);
  });

  it("B28 R2718000 a written setWatermarks is what the next page load reads, the other keys kept", async () => {
    expect(CARD_SETTINGS_DEFAULTS.setWatermarks).toBe(true);
    writeCardSettings({ setWatermarks: false });
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: true, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: false, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 a written value is what the next page load reads", async () => {
    writeCardSettings({ hoverPreviews: false });
    const fresh = await freshSettings();
    expect(fresh.readCardSettings()).toEqual({ hoverPreviews: false, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 an empty patch changes nothing and returns the current settings", () => {
    writeCardSettings({ animatedFoil: false });
    expect(writeCardSettings({})).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
    expect(readCardSettings()).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 writing never changes CARD_SETTINGS_DEFAULTS", () => {
    writeCardSettings({ hoverPreviews: false, animatedFoil: false });
    expect(CARD_SETTINGS_DEFAULTS).toEqual({ hoverPreviews: true, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 writeCardSettings keeps working in memory when setItem throws", () => {
    breakStorage(["setItem"]);
    let next: CardSettings | undefined;
    expect(() => {
      next = writeCardSettings({ hoverPreviews: false });
    }).not.toThrow();
    expect(next).toEqual({ hoverPreviews: false, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
    expect(readCardSettings()).toEqual({ hoverPreviews: false, animatedFoil: true, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("B28 writeCardSettings keeps working in memory when getItem and setItem both throw", () => {
    breakStorage(["getItem", "setItem"]);
    let next: CardSettings | undefined;
    expect(() => {
      next = writeCardSettings({ animatedFoil: false });
    }).not.toThrow();
    expect(next).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
    expect(readCardSettings()).toEqual({ hoverPreviews: true, animatedFoil: false, fullArt: true, opponentCosmetics: true, setWatermarks: true, rarityFoil: false, deviceTilt: false, boardNames: "artFirst", boardDefaultLooks: false });
  });

  it("R3339000 boardNames setting defaults to artFirst, writes always/never, and resets invalid values", () => {
    expect(CARD_SETTINGS_DEFAULTS.boardNames).toBe("artFirst");
    expect(readCardSettings().boardNames).toBe("artFirst");

    writeCardSettings({ boardNames: "always" });
    expect(readCardSettings().boardNames).toBe("always");

    writeCardSettings({ boardNames: "never" });
    expect(readCardSettings().boardNames).toBe("never");

    // Invalid values fall back to default
    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ boardNames: "invalid" }));
    expect(readCardSettings().boardNames).toBe("artFirst");
  });

  it("R9235000 boardDefaultLooks is off for a new player and for older stored settings, and survives a reload", async () => {
    expect(CARD_SETTINGS_DEFAULTS.boardDefaultLooks).toBe(false);
    window.localStorage.clear();
    expect((await freshSettings()).readCardSettings().boardDefaultLooks).toBe(false);

    // Stored before the setting existed.
    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ animatedFoil: false, boardNames: "never" }));
    expect((await freshSettings()).readCardSettings().boardDefaultLooks).toBe(false);

    writeCardSettings({ boardDefaultLooks: true });
    expect((await freshSettings()).readCardSettings()).toMatchObject({ boardDefaultLooks: true, animatedFoil: false, boardNames: "never" });
    writeCardSettings({ boardDefaultLooks: false });
    expect((await freshSettings()).readCardSettings().boardDefaultLooks).toBe(false);
  });
});

describe("subscribing (B28)", () => {
  it("B28 subscribeCardSettings calls its listener on every write, and not after unsubscribing", () => {
    const listener = vi.fn<() => void>();
    const unsubscribe = subscribeCardSettings(listener);
    writeCardSettings({ hoverPreviews: false });
    writeCardSettings({ animatedFoil: false });
    expect(listener).toHaveBeenCalledTimes(2);

    unsubscribe();
    writeCardSettings({ hoverPreviews: true });
    expect(listener).toHaveBeenCalledTimes(2);
  });

  it("B28 useCardSettings re-renders on every write", () => {
    render(createElement(Probe));
    const probe = screen.getByTestId("probe");
    expect(probe).toHaveTextContent("true|true");

    act(() => {
      writeCardSettings({ hoverPreviews: false });
    });
    expect(probe).toHaveTextContent("false|true");

    act(() => {
      writeCardSettings({ animatedFoil: false });
    });
    expect(probe).toHaveTextContent("false|false");

    act(() => {
      writeCardSettings({ hoverPreviews: true });
    });
    expect(probe).toHaveTextContent("true|false");
  });

  it("B28 useCardSettings follows writes even when storage throws", () => {
    breakStorage(["getItem", "setItem"]);
    render(createElement(Probe));
    act(() => {
      writeCardSettings({ hoverPreviews: false });
    });
    expect(screen.getByTestId("probe")).toHaveTextContent("false|true");
  });
});

describe("another tab's storage events (B28)", () => {
  /** Another tab's write, as the browser tells this one: storage already holds the new value. */
  function storageEvent(key: string | null): void {
    window.dispatchEvent(new StorageEvent("storage", { key }));
  }

  it("B28 re-renders a subscribed card face when another tab writes, with no reload", () => {
    render(createElement(Probe));
    expect(screen.getByTestId("probe")).toHaveTextContent("true|true");

    // Tab A writes; this tab's browser updates storage, then fires the event.
    window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: false, animatedFoil: false }));
    act(() => {
      storageEvent(CARD_SETTINGS_KEY);
    });
    expect(screen.getByTestId("probe")).toHaveTextContent("false|false");
  });

  it("B28 ignores another tab's writes under other keys, and follows its clear", () => {
    const listener = vi.fn<() => void>();
    const stop = subscribeCardSettings(listener);
    try {
      window.localStorage.setItem("jackioh.settings", JSON.stringify({ hoverPreviews: false }));
      storageEvent("jackioh.settings");
      expect(listener).not.toHaveBeenCalled();
      expect(readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);

      window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: false }));
      window.localStorage.clear();
      act(() => {
        storageEvent(null);
      });
      expect(listener).toHaveBeenCalledTimes(1);
      expect(readCardSettings()).toEqual(CARD_SETTINGS_DEFAULTS);
    } finally {
      stop();
    }
  });

  it("B28 listens while any subscriber is left and lets go after the last", () => {
    const remove = vi.spyOn(window, "removeEventListener");
    const first = vi.fn<() => void>();
    const second = vi.fn<() => void>();
    try {
      const stopFirst = subscribeCardSettings(first);
      const stopSecond = subscribeCardSettings(second);
      stopFirst();
      window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ hoverPreviews: false }));
      storageEvent(CARD_SETTINGS_KEY);
      expect(second).toHaveBeenCalledTimes(1);
      expect(first).not.toHaveBeenCalled();
      expect(remove).not.toHaveBeenCalledWith("storage", expect.any(Function));
      stopSecond();
      expect(remove).toHaveBeenCalledWith("storage", expect.any(Function));
      const calls = second.mock.calls.length;
      window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ animatedFoil: false }));
      storageEvent(CARD_SETTINGS_KEY);
      expect(second).toHaveBeenCalledTimes(calls);
    } finally {
      remove.mockRestore();
    }
  });

  it("B28 a storage event heals a write the browser refused", () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage setItem is unavailable");
    });
    const listener = vi.fn<() => void>();
    const stop = subscribeCardSettings(listener);
    try {
      writeCardSettings({ hoverPreviews: false });
      expect(readCardSettings().hoverPreviews).toBe(false);
      const calls = listener.mock.calls.length;

      // Storage works again, and another tab writes something else.
      setItem.mockRestore();
      window.localStorage.setItem(CARD_SETTINGS_KEY, JSON.stringify({ animatedFoil: false }));
      storageEvent(CARD_SETTINGS_KEY);
      expect(readCardSettings()).toEqual({ ...CARD_SETTINGS_DEFAULTS, animatedFoil: false });
      expect(listener.mock.calls.length).toBeGreaterThan(calls);
    } finally {
      stop();
    }
  });
});

describe("board names", () => {
  it("isBoardNamesOption accepts the three board-names options and nothing else", () => {
    for (const option of BOARD_NAMES_VALUES) expect(isBoardNamesOption(option)).toBe(true);
    for (const other of ["Always", "", null, undefined, 1]) expect(isBoardNamesOption(other)).toBe(false);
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
      const next = writeCardSettings({ rarityFoil: true });
      expect(next.rarityFoil).toBe(true);
      expect(readCardSettings().rarityFoil).toBe(true);
      expect(isCardSettingsUnsaved()).toBe(true);
      expect(window.localStorage.getItem(CARD_SETTINGS_KEY)).toBeNull();
    } finally {
      storage.restore();
    }
    expect(retryCardSettingsPersist()).toBe(true);
    expect(isCardSettingsUnsaved()).toBe(false);
    expect(JSON.parse(window.localStorage.getItem(CARD_SETTINGS_KEY) ?? "null")).toMatchObject({ rarityFoil: true });
  });

  it("R6984000 Try again with storage still refusing keeps the refusal and the choice", () => {
    const storage = breakWrites();
    try {
      writeCardSettings({ fullArt: false });
      expect(retryCardSettingsPersist()).toBe(false);
      expect(isCardSettingsUnsaved()).toBe(true);
      expect(readCardSettings().fullArt).toBe(false);
    } finally {
      storage.restore();
    }
  });

  it("R6984000 with storage working no write ever says it was refused", () => {
    writeCardSettings({ rarityFoil: true });
    expect(isCardSettingsUnsaved()).toBe(false);
    expect(retryCardSettingsPersist()).toBe(true);
    expect(isCardSettingsUnsaved()).toBe(false);
  });
});
