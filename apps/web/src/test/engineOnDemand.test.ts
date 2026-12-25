// #9033: `setup.ts` loads the engine on a test file's first call to it. One test, so no other one in this file
// can have called the engine first.

import { describe, expect, it } from "vitest";

import { catalogVersion } from "../wasm/index.ts";
import { setupLoadedEngine } from "./setup.ts";

describe("#9033 the engine on demand", () => {
  it("#9033 a file that has not called the engine has not loaded it, and its first call does", () => {
    expect(setupLoadedEngine()).toBe(false);

    expect(catalogVersion()).not.toBe("");

    expect(setupLoadedEngine()).toBe(true);
  });
});
