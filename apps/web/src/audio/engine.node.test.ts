// @vitest-environment node

import { afterEach, describe, expect, it, vi } from "vitest";

import { browserLifecycle } from "./engine.ts";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("browserLifecycle without a page", () => {
  it("is null without a document, without a window, or without both", () => {
    expect(browserLifecycle()).toBeNull();
    vi.stubGlobal("window", {});
    expect(browserLifecycle()).toBeNull();
    vi.unstubAllGlobals();
    vi.stubGlobal("document", {});
    expect(browserLifecycle()).toBeNull();
  });
});
