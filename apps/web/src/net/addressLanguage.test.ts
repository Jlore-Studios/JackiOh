// R9564000: a start whose Chinese does not load is tried again behind the English page. The prefixed address's side of it is
// routes/zh-cn.test.tsx's, the real browser's asking again e2e/cypress/e2e/67-language-retry.cy.ts's.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  LOCALES,
  LOCALE_LOAD_TIMEOUT_MS,
  LOCALE_STORAGE_KEY,
  LOCALE_VISITS_STORAGE_KEY,
  getLocale,
  getLocaleSwitch,
  resetLocale,
  resetLocaleForTests,
  setLocale,
  t,
  type Dictionary,
} from "../i18n/i18n.ts";
import { START_RETRY_WAITS_MS, bootLocale } from "./addressLanguage.ts";

const [FIRST_WAIT, SECOND_WAIT, THIRD_WAIT] = START_RETRY_WAITS_MS as [number, number, number];
/** Longer than every timed try, its wait and its time limit together. */
const LONG_AFTER = 600_000;
const CHINESE: Dictionary = { Back: "返回" };
const IDLE = { switching: null, failed: null };

type Call = { resolve: (value: Dictionary) => void; reject: (cause: unknown) => void };

/** Every ask for Chinese from here on, each answered by the test. */
function stalledLoad(): Call[] {
  const calls: Call[] = [];
  vi.spyOn(LOCALES["zh-CN"] as { load: () => Promise<Dictionary> }, "load").mockImplementation(
    () =>
      new Promise<Dictionary>((resolve, reject) => {
        calls.push({ resolve, reject });
      }),
  );
  return calls;
}

const passed = (ms = 0): Promise<unknown> => vi.advanceTimersByTimeAsync(ms);

async function fail(call: Call | undefined): Promise<void> {
  call?.reject(new Error("offline"));
  await passed();
}

async function land(call: Call | undefined): Promise<void> {
  call?.resolve(CHINESE);
  await passed();
}

/** A boot on a device that chose Chinese, whose first load fails: the page is in English. */
async function failedStart(): Promise<Call[]> {
  window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
  const calls = stalledLoad();
  const booted = bootLocale();
  await fail(calls[0]);
  await expect(booted).resolves.toBe("en");
  return calls;
}

const networkReturns = (): boolean => window.dispatchEvent(new Event("online"));

function tabTurns(visibility: DocumentVisibilityState): void {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(visibility);
  document.dispatchEvent(new Event("visibilitychange"));
}

function otherTabChooses(locale: "en" | "zh-CN"): void {
  window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  window.dispatchEvent(new StorageEvent("storage", { key: LOCALE_STORAGE_KEY, newValue: locale }));
}

/** Nothing asks for Chinese again, whatever the time or the page does. */
async function expectNoMoreTries(calls: Call[]): Promise<void> {
  const asked = calls.length;
  networkReturns();
  tabTurns("visible");
  await passed(LONG_AFTER);
  expect(calls).toHaveLength(asked);
  expect(vi.getTimerCount()).toBe(0);
}

beforeEach(() => {
  resetLocaleForTests();
  window.localStorage.clear();
  window.history.replaceState(null, "", "/");
  vi.useFakeTimers();
});

afterEach(() => {
  resetLocaleForTests();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("R9564000 a start whose language did not load tries again", () => {
  it("R9564000 a start whose Chinese fails to load draws in English and turns Chinese when a later try lands", async () => {
    const calls = await failedStart();
    expect(getLocale()).toBe("en");
    expect(calls).toHaveLength(1);

    await passed(FIRST_WAIT - 1);
    expect(calls).toHaveLength(1);
    await passed(1);
    expect(calls).toHaveLength(2);
    expect(getLocaleSwitch()).toEqual(IDLE);
    await fail(calls[1]);
    expect(getLocaleSwitch()).toEqual(IDLE);

    await passed(SECOND_WAIT - 1);
    expect(calls).toHaveLength(2);
    await passed(1);
    await land(calls[2]);
    expect(getLocale()).toBe("zh-CN");
    expect(t("Back")).toBe("返回");
    expect(document.documentElement.lang).toBe("zh-CN");
    await expectNoMoreTries(calls);
  });

  it("R9564000 the late change writes nothing to storage and leaves the visit count alone", async () => {
    // No stored choice: the browser's own Chinese, which a try must not write down.
    vi.spyOn(navigator, "languages", "get").mockReturnValue(["zh-CN"]);
    window.localStorage.setItem(LOCALE_VISITS_STORAGE_KEY, "1");
    const calls = stalledLoad();
    const booted = bootLocale();
    await fail(calls[0]);
    await booted;
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("2");

    const writes = vi.spyOn(Storage.prototype, "setItem");
    await passed(FIRST_WAIT);
    await land(calls[1]);
    expect(getLocale()).toBe("zh-CN");
    expect(writes).not.toHaveBeenCalled();
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBeNull();
    expect(window.localStorage.getItem(LOCALE_VISITS_STORAGE_KEY)).toBe("2");
  });

  it("R9564000 a language chosen during a wait is kept and ends the tries", async () => {
    const calls = await failedStart();
    await setLocale("en");
    expect(vi.getTimerCount()).toBe(0);
    await expectNoMoreTries(calls);
    expect(getLocale()).toBe("en");
  });

  it("R9564000 a language chosen during a try is kept, though the try lands after it", async () => {
    const calls = await failedStart();
    await passed(FIRST_WAIT);
    await setLocale("en");
    await land(calls[1]);
    expect(getLocale()).toBe("en");
    await expectNoMoreTries(calls);
  });

  it("R9564000 a switch still loading when a try is due is left alone", async () => {
    const calls = await failedStart();
    const switched = setLocale("zh-CN");
    await passed(FIRST_WAIT);
    networkReturns();
    expect(calls).toHaveLength(2);
    expect(getLocaleSwitch()).toEqual({ switching: "zh-CN", failed: null });
    await land(calls[1]);
    await expect(switched).resolves.toBe("zh-CN");
    expect(window.localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("zh-CN");
    await expectNoMoreTries(calls);
  });

  it("R9564000 a switch that fails ends the tries, so the notice stays true", async () => {
    const calls = await failedStart();
    const switched = setLocale("zh-CN");
    await fail(calls[1]);
    await expect(switched).resolves.toBe("en");
    expect(getLocaleSwitch()).toEqual({ switching: null, failed: "zh-CN" });
    await expectNoMoreTries(calls);
    expect(getLocale()).toBe("en");
  });

  it("R9564000 settings' reset ends the tries, and its own failed load is not tried again", async () => {
    vi.spyOn(navigator, "languages", "get").mockReturnValue(["zh-CN"]);
    const calls = await failedStart();
    const reset = resetLocale();
    await fail(calls[1]);
    await expect(reset).resolves.toBe("en");
    await expectNoMoreTries(calls);
  });

  it("R9564000 another tab choosing the language already shown ends the tries", async () => {
    const calls = await failedStart();
    otherTabChooses("en");
    expect(vi.getTimerCount()).toBe(0);
    await expectNoMoreTries(calls);
  });

  it("R9564000 another tab choosing the language already shown during a try drops what the try brings", async () => {
    const calls = await failedStart();
    await passed(FIRST_WAIT);
    otherTabChooses("en");
    await land(calls[1]);
    expect(getLocale()).toBe("en");
    await expectNoMoreTries(calls);
  });

  it("R9564000 another tab choosing the language already shown during the first load leaves that load, and no try", async () => {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
    const calls = stalledLoad();
    const booted = bootLocale();
    otherTabChooses("en");
    await fail(calls[0]);
    await expect(booted).resolves.toBe("en");
    await expectNoMoreTries(calls);
  });

  it("R9564000 a try that stalls gives up at LOCALE_LOAD_TIMEOUT_MS and the next one runs", async () => {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
    const calls = stalledLoad();
    const booted = bootLocale();
    // The first load keeps no limit (R7681000).
    let drawn = false;
    void booted.then(() => {
      drawn = true;
    });
    await passed(LONG_AFTER);
    expect(drawn).toBe(false);
    await fail(calls[0]);

    await passed(FIRST_WAIT);
    await passed(LOCALE_LOAD_TIMEOUT_MS);
    expect(getLocaleSwitch()).toEqual(IDLE);
    await passed(SECOND_WAIT - 1);
    expect(calls).toHaveLength(2);
    await passed(1);
    expect(calls).toHaveLength(3);
    // The file given up on changes nothing when it arrives.
    await land(calls[1]);
    expect(getLocale()).toBe("en");
    await land(calls[2]);
    expect(getLocale()).toBe("zh-CN");
  });

  it("R9564000 the tries stop at the limit, and the network returning or the tab showing makes one more", async () => {
    const calls = await failedStart();
    for (const wait of [FIRST_WAIT, SECOND_WAIT, THIRD_WAIT]) {
      await passed(wait);
      await fail(calls.at(-1));
    }
    expect(calls).toHaveLength(4);
    await passed(LONG_AFTER);
    expect(calls).toHaveLength(4);

    networkReturns();
    expect(calls).toHaveLength(5);
    await fail(calls[4]);
    await passed(LONG_AFTER);
    expect(calls).toHaveLength(5);

    tabTurns("hidden");
    expect(calls).toHaveLength(5);
    tabTurns("visible");
    expect(calls).toHaveLength(6);
    await land(calls[5]);
    expect(getLocale()).toBe("zh-CN");
    await expectNoMoreTries(calls);
  });

  it("R9564000 a wake during a wait runs that try at once, and a wake during a try does nothing", async () => {
    const calls = await failedStart();
    networkReturns();
    expect(calls).toHaveLength(2);
    networkReturns();
    tabTurns("visible");
    expect(calls).toHaveLength(2);
    await fail(calls[1]);
    // The first wait's timer is spent with its try: the next is the second wait.
    await passed(SECOND_WAIT - 1);
    expect(calls).toHaveLength(2);
    await passed(1);
    expect(calls).toHaveLength(3);
  });

  it("R9564000 an English start never asks for Chinese and listens for no wake", async () => {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, "en");
    const load = vi.spyOn(LOCALES["zh-CN"], "load");
    const onWindow = vi.spyOn(window, "addEventListener");
    const onDocument = vi.spyOn(document, "addEventListener");
    await expect(bootLocale()).resolves.toBe("en");
    expect(onWindow.mock.calls.map(([type]) => type)).not.toContain("online");
    expect(onDocument.mock.calls.map(([type]) => type)).not.toContain("visibilitychange");
    expect(vi.getTimerCount()).toBe(0);
    networkReturns();
    await passed(LONG_AFTER);
    expect(load).not.toHaveBeenCalled();
  });
});
