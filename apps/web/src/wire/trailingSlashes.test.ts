// The shared trailing-slash trim (`./trailingSlashes.ts`): a char loop, not a regex, so a long slash
// run ends; empty stays empty and the `|| "/"` fallbacks stay with the callers.

import { describe, expect, it } from "vitest";

import { stripTrailingSlashes } from "./trailingSlashes.ts";

describe("stripTrailingSlashes", () => {
  it("strips trailing slashes without a regex, empty stays empty", () => {
    expect(stripTrailingSlashes("https://project.supabase.test///")).toBe("https://project.supabase.test");
    expect(stripTrailingSlashes("/login")).toBe("/login");
    expect(stripTrailingSlashes("a/b//")).toBe("a/b");
    expect(stripTrailingSlashes("a//b")).toBe("a//b");
    expect(stripTrailingSlashes("/")).toBe("");
    expect(stripTrailingSlashes("")).toBe("");
  });

  it("a long slash run terminates", () => {
    expect(stripTrailingSlashes(`https://project.supabase.test/${"/".repeat(100_000)}`)).toBe(
      "https://project.supabase.test",
    );
  });
});
