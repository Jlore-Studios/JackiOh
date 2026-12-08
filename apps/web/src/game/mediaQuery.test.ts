// #6062: `queryList` asks the browser for each query's list once and keeps it, asking afresh when
// `window.matchMedia` is swapped; `subscribeTo` listens on that same list.

import { afterEach, describe, expect, it, vi } from "vitest";
import { queryList, subscribeTo } from "./mediaQuery.ts";

const QUERY = "(max-width: 6062px)";
const original = window.matchMedia;

function fakeList(query: string): MediaQueryList {
  return {
    media: query,
    matches: false,
    onchange: null,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    addListener: () => undefined,
    removeListener: () => undefined,
    dispatchEvent: () => false,
  } as unknown as MediaQueryList;
}

/** Installs a new `matchMedia` that builds a new list on every call, and returns it. */
function install(): ReturnType<typeof vi.fn<(query: string) => MediaQueryList>> {
  const ask = vi.fn((query: string) => fakeList(query));
  window.matchMedia = ask as unknown as typeof window.matchMedia;
  return ask;
}

afterEach(() => {
  Object.defineProperty(window, "matchMedia", { writable: true, value: original });
});

describe("queryList", () => {
  it("#6062 two reads of one query ask matchMedia once and return the same list", () => {
    const ask = install();
    const first = queryList(QUERY);
    expect(queryList(QUERY)).toBe(first);
    expect(ask).toHaveBeenCalledTimes(1);
  });

  it("#6062 a swapped matchMedia is asked afresh and the old list is not returned", () => {
    install();
    const old = queryList(QUERY);
    const ask = install();
    const fresh = queryList(QUERY);
    expect(ask).toHaveBeenCalledTimes(1);
    expect(fresh).not.toBe(old);
    expect(fresh).toBe(ask.mock.results[0]?.value);
  });

  it("#6062 a host without matchMedia reads null, and one that throws reads null and is asked again", () => {
    Object.defineProperty(window, "matchMedia", { writable: true, value: undefined });
    expect(queryList(QUERY)).toBeNull();
    const ask = vi.fn(() => {
      throw new Error("no media queries");
    });
    window.matchMedia = ask as unknown as typeof window.matchMedia;
    expect(queryList(QUERY)).toBeNull();
    expect(queryList(QUERY)).toBeNull();
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("#6062 subscribeTo listens on the same list queryList returns", () => {
    install();
    const list = queryList(QUERY);
    const onChange = (): void => undefined;
    const unsubscribe = subscribeTo(QUERY, onChange);
    expect(list?.addEventListener).toHaveBeenCalledWith("change", onChange);
    unsubscribe();
    expect(list?.removeEventListener).toHaveBeenCalledWith("change", onChange);
  });
});
