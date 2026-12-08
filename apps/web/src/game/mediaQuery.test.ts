// #6062: `queryList` asks the browser once per query text, not on every render of every card, and asks
// afresh when `window.matchMedia` is swapped.

import { afterEach, describe, expect, it, vi } from "vitest";

import { queryList } from "./mediaQuery.ts";

const QUERY = "(max-width: 1px)";

/** A stub `MediaQueryList` for `text`. */
function list(text: string): MediaQueryList {
  return { media: text, matches: false, addEventListener: () => undefined, removeEventListener: () => undefined } as unknown as MediaQueryList;
}

const original = window.matchMedia;

afterEach(() => {
  Object.defineProperty(window, "matchMedia", { writable: true, configurable: true, value: original });
});

describe("#6062 queryList keeps one list per query", () => {
  it("two reads of one query ask matchMedia once", () => {
    const ask = vi.fn(list);
    window.matchMedia = ask;
    const first = queryList(QUERY);
    expect(queryList(QUERY)).toBe(first);
    expect(ask).toHaveBeenCalledTimes(1);
    queryList("(min-width: 1px)");
    expect(ask).toHaveBeenCalledTimes(2);
  });

  it("a swapped matchMedia is asked afresh", () => {
    const before = vi.fn(list);
    window.matchMedia = before;
    const first = queryList(QUERY);
    const after = vi.fn(list);
    window.matchMedia = after;
    const second = queryList(QUERY);
    expect(after).toHaveBeenCalledTimes(1);
    expect(second).not.toBe(first);
  });

  it("a host without matchMedia reads null", () => {
    Object.defineProperty(window, "matchMedia", { writable: true, configurable: true, value: undefined });
    expect(queryList(QUERY)).toBeNull();
  });

  it("a matchMedia that throws reads null and is asked again next time", () => {
    const ask = vi.fn(() => {
      throw new Error("no media");
    });
    window.matchMedia = ask;
    expect(queryList(QUERY)).toBeNull();
    expect(queryList(QUERY)).toBeNull();
    expect(ask).toHaveBeenCalledTimes(2);
  });
});
