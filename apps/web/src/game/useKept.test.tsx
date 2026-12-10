// #5873: `useKept` keeps one identity for a value whose contents did not change, without a ref read in render.

import { renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { useKept } from "./useKept.ts";

const sameJson = (kept: unknown, next: unknown): boolean => JSON.stringify(kept) === JSON.stringify(next);

describe("#5873 useKept", () => {
  it("returns the first value while later ones hold the same contents, and a changed one at once", () => {
    const first = { lane: 1 };
    const { result, rerender } = renderHook(({ value }) => useKept(value, sameJson), { initialProps: { value: first } });
    expect(result.current).toBe(first);
    rerender({ value: { lane: 1 } });
    expect(result.current, "same contents keep the first object").toBe(first);
    const changed = { lane: 2 };
    rerender({ value: changed });
    expect(result.current, "a change shows in the render that brings it").toBe(changed);
    rerender({ value: { lane: 2 } });
    expect(result.current, "and is the one kept from then on").toBe(changed);
  });
});
