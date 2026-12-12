// @vitest-environment node
// Holds the Traffic tab's container math (worker/traffic.ts) to the spend workflow
// (.github/workflows/cf-spend.yml): each side keeps its own copy of the sample length and the
// monthly price, so a one-sided edit must fail loudly instead of showing two dollar figures.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const ADMIN = dirname(fileURLToPath(import.meta.url));

/** `export const NAME = 123;` in a TypeScript source file. */
const defined = (source: string, name: string): number | undefined => {
  const value = new RegExp(`^export const ${name} = (\\d+);$`, "mu").exec(source)?.[1];
  return value === undefined ? undefined : Number(value);
};

describe("the Traffic tab's container math is held to the spend workflow", () => {
  it("holds the container sample length and monthly price to cf-spend.yml's", () => {
    // Read only on both sides: the bot may not change anything under .github/, and traffic.ts is
    // matched from its source because it answers through the Worker's `caches.default`, which the
    // dashboard program (DOM lib) does not declare, so it cannot be imported here. The anchored
    // matches keep comments and shell (`$SAMPLE_SECONDS`) from passing while the numbers disagree,
    // and compare numerically because the workflow quotes both values ("10", "27").
    const traffic = readFileSync(join(ADMIN, "worker/traffic.ts"), "utf8");
    const spend = readFileSync(join(ADMIN, "../../.github/workflows/cf-spend.yml"), "utf8");
    const env = (name: string): string | undefined => new RegExp(`^ {2}${name}: "?([^"\\n]*)"?$`, "mu").exec(spend)?.[1];
    expect(Number(env("SAMPLE_SECONDS"))).toBe(defined(traffic, "CONTAINER_SAMPLE_SECONDS"));
    expect(Number(env("CONTAINER_DOLLARS_A_MONTH"))).toBe(defined(traffic, "CONTAINER_DOLLARS_A_MONTH"));
  });
});
