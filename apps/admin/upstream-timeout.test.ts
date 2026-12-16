// @vitest-environment node
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { UPSTREAM_TIMEOUT_MS } from "./worker/headers.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");

describe("#7796 the dashboard Worker's upstream timeout", () => {
  it("holds UPSTREAM_TIMEOUT_MS to the server's ALERT_TIMEOUT_MS", () => {
    const config = readFileSync(join(ROOT, "crates/server/src/config.rs"), "utf8");
    const raw = /pub const ALERT_TIMEOUT_MS: u64 = ([0-9_]+);/u.exec(config)?.[1];
    expect(raw, "ALERT_TIMEOUT_MS not found in crates/server/src/config.rs").toBeDefined();
    expect(UPSTREAM_TIMEOUT_MS).toBe(Number(raw?.replaceAll("_", "")));
  });
});
