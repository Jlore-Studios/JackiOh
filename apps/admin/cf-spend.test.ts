// @vitest-environment node
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const ADMIN = dirname(fileURLToPath(import.meta.url));

const defined = (source: string, name: string): number | undefined => {
  const value = new RegExp(`^export const ${name} = (\\d+);$`, "mu").exec(source)?.[1];
  return value === undefined ? undefined : Number(value);
};

describe("the Traffic tab's container math is held to the spend workflow", () => {
  it("holds the container sample length and monthly price to cf-spend.yml's", () => {
    // traffic.ts is read as source: it needs the Worker's `caches.default`, so it cannot be imported here.
    const traffic = readFileSync(join(ADMIN, "worker/traffic.ts"), "utf8");
    const spend = readFileSync(join(ADMIN, "../../.github/workflows/cf-spend.yml"), "utf8");
    const env = (name: string): string | undefined => new RegExp(`^ {2}${name}: "?([^"\\n]*)"?$`, "mu").exec(spend)?.[1];
    expect(Number(env("SAMPLE_SECONDS"))).toBe(defined(traffic, "CONTAINER_SAMPLE_SECONDS"));
    expect(Number(env("CONTAINER_DOLLARS_A_MONTH"))).toBe(defined(traffic, "CONTAINER_DOLLARS_A_MONTH"));
  });
});
