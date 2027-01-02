// #8814: a Copy button's state: Copied for COPIED_MS after a write that worked, a refusal reported, and
// nothing left running once the screen is gone.

import { act, cleanup, renderHook } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { settle } from "../test/settle.ts";
import { COPIED_MS, useCopied } from "./useCopied.ts";

function stubClipboard(writeText: (text: string) => Promise<void>): void {
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  Reflect.deleteProperty(navigator, "clipboard");
});

describe("#8814 useCopied", () => {
  it("#8814 copied goes back after COPIED_MS, and a second copy restarts the delay", async () => {
    const writeText = vi.fn(async (_text: string): Promise<void> => {});
    stubClipboard(writeText);
    // Under StrictMode, whose second mount must not leave the hook taking itself for unmounted.
    const { result } = renderHook(() => useCopied(), { wrapper: StrictMode });
    expect(result.current.copied).toBe(false);

    result.current.copy("first");
    await settle({ advance: 0 });
    expect(writeText).toHaveBeenCalledWith("first");
    expect(result.current.copied).toBe(true);

    await settle({ advance: COPIED_MS - 1 });
    expect(result.current.copied).toBe(true);
    result.current.copy("again");
    await settle({ advance: 0 });
    await settle({ advance: COPIED_MS - 1 });
    expect(result.current.copied).toBe(true);
    await settle({ advance: 1 });
    expect(result.current.copied).toBe(false);
    expect(result.current.refused).toBe(false);
  });

  it("#8814 a refused or missing clipboard reports refused, and the next success clears it", async () => {
    const { result } = renderHook(() => useCopied());

    // jsdom offers no clipboard at all.
    result.current.copy("text");
    await settle({ advance: 0 });
    expect(result.current.refused).toBe(true);
    expect(result.current.copied).toBe(false);

    stubClipboard(async () => {});
    result.current.copy("text");
    await settle({ advance: 0 });
    expect(result.current.refused).toBe(false);
    expect(result.current.copied).toBe(true);

    await settle({ advance: COPIED_MS });
    stubClipboard(() => Promise.reject(new Error("denied")));
    result.current.copy("text");
    await settle({ advance: 0 });
    expect(result.current.refused).toBe(true);
    // The refusal has no timer of its own.
    await settle({ advance: COPIED_MS });
    expect(result.current.refused).toBe(true);
  });

  it("#10973 the copy's promise settles the write: no clipboard and refusal read false, success true", async () => {
    const { result } = renderHook(() => useCopied());

    // jsdom offers no clipboard at all: a refusal, without throwing.
    let outcome: boolean | null = null;
    await act(async () => {
      outcome = await result.current.copy("text");
    });
    expect(outcome).toBe(false);
    expect(result.current.refused).toBe(true);
    expect(result.current.copied).toBe(false);

    stubClipboard(() => Promise.reject(new Error("denied")));
    await act(async () => {
      outcome = await result.current.copy("text");
    });
    expect(outcome).toBe(false);
    expect(result.current.refused).toBe(true);
    expect(result.current.copied).toBe(false);

    stubClipboard(async () => {});
    await act(async () => {
      outcome = await result.current.copy("text");
    });
    expect(outcome).toBe(true);
    expect(result.current.copied).toBe(true);
    expect(result.current.refused).toBe(false);
  });

  it("#8814 a refusal while Copied shows drops it", async () => {
    stubClipboard(async () => {});
    const { result } = renderHook(() => useCopied());
    result.current.copy("text");
    await settle({ advance: 0 });
    expect(result.current.copied).toBe(true);

    stubClipboard(() => Promise.reject(new Error("denied")));
    result.current.copy("text");
    await settle({ advance: 0 });
    expect(result.current.copied).toBe(false);
    expect(result.current.refused).toBe(true);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("#8814 unmounting clears the timer, and a write that lands after it starts none", async () => {
    stubClipboard(async () => {});
    const shown = renderHook(() => useCopied());
    shown.result.current.copy("text");
    await settle({ advance: 0 });
    expect(vi.getTimerCount()).toBe(1);
    shown.unmount();
    expect(vi.getTimerCount()).toBe(0);

    let land: () => void = () => undefined;
    stubClipboard(
      () =>
        new Promise<void>((resolve) => {
          land = resolve;
        }),
    );
    const left = renderHook(() => useCopied());
    left.result.current.copy("text");
    await settle({ advance: 0 });
    left.unmount();
    land();
    await settle({ advance: 0 });
    expect(vi.getTimerCount()).toBe(0);
  });
});
