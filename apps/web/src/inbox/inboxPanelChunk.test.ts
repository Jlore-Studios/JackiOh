// #9059: the inbox sheet's chunk starts on bell interest, never while the browser asks to save data and never
// signed out.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { signIn } from "../test/stubServer.ts";
import { inboxPanelChunk, prefetchInboxPanel, resetInboxPanelPrefetchForTests } from "./inboxPanelChunk.ts";

const stubModule = { default: (): null => null };

beforeEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  resetInboxPanelPrefetchForTests();
});

afterEach(() => {
  window.localStorage.clear();
  window.sessionStorage.clear();
  Reflect.deleteProperty(navigator, "connection");
  vi.restoreAllMocks();
  resetInboxPanelPrefetchForTests();
});

describe("#9059 prefetching the inbox panel", () => {
  it("#9059 interest in the bell prefetches the panel chunk once", () => {
    signIn("tok-inbox");
    const load = vi.spyOn(inboxPanelChunk, "load").mockResolvedValue(stubModule);
    prefetchInboxPanel();
    prefetchInboxPanel();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("#9059 prefetching stops while the browser asks to save data", () => {
    signIn("tok-inbox");
    Object.defineProperty(navigator, "connection", { value: { saveData: true }, configurable: true });
    const load = vi.spyOn(inboxPanelChunk, "load").mockResolvedValue(stubModule);
    prefetchInboxPanel();
    expect(load).not.toHaveBeenCalled();
  });

  it("#9059 a signed-out visitor prefetches no panel bytes", () => {
    const load = vi.spyOn(inboxPanelChunk, "load").mockResolvedValue(stubModule);
    prefetchInboxPanel();
    expect(load).not.toHaveBeenCalled();
  });
});
