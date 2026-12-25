// #6821: every container-read server env name reaches the container or is excluded with a reason.
//
// The server reads its environment in `crates/server/src/env.rs` (`SERVER_ONLY_ENV_VARS` lists every
// name `load_env` reads). The Worker builds the container's environment from `SERVER_VARS` and
// `SERVER_SECRETS` (`containerEnv` in `src/routing.ts`). Before this issue, two names the server
// reads (`SUPABASE_JWKS_URL`, `GITHUB_ISSUES_REPO`) were in neither Worker list, so an operator who
// set one got no error and the server ran its default. This test fails when the two lists drift apart
// again: a new container-read server name must either be passed through or be added to the documented
// exclusion below with its reason.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { SERVER_SECRETS, SERVER_VARS } from "./routing.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");

/** A server env name the Worker intentionally never sends, and why. */
const RUNTIME_ONLY: Record<string, string> = {
  // The Worker sets both itself (`containerEnv` in `src/routing.ts`), never from its own environment.
  PORT: "the Worker sets the container's port itself",
  NODE_ENV: "the Worker sets the container's NODE_ENV itself (production, which keeps E2E=1 refused)",
  // Refused together with production, never a deploy setting (`env.rs`).
  E2E: "end-to-end mode, never a deploy setting",
  // Passed separately by `containerEnv` (the deploy names it with `--var DEPLOYED_COMMIT`), not via the lists.
  DEPLOYED_COMMIT: "passed separately by containerEnv, not via the lists",
  // The Worker intentionally sends none: the server reports a stale one and keeps its compiled-in
  // catalog (SURFACE §11.3, `env.rs`).
  CATALOG_VERSION: "the Worker intentionally sends no catalog version; the server keeps its compiled-in one",
  // #9323: unset is Supabase, which every site is on. The change that lets a site run on Amplify passes it.
  DATABASE_KIND: "no site is on Amplify yet, and unset is Supabase",
  AWS_ACCESS_KEY_ID: "read only when DATABASE_KIND is amplify",
  AWS_SECRET_ACCESS_KEY: "read only when DATABASE_KIND is amplify",
  AWS_REGION: "read only when DATABASE_KIND is amplify",
};

function serverOnlyEnvVars(): string[] {
  const envRs = readFileSync(join(ROOT, "crates/server/src/env.rs"), "utf8");
  const block = /pub const SERVER_ONLY_ENV_VARS:[^=]*=\s*&\[(.*?)\];/us.exec(envRs)?.[1];
  expect(block, "SERVER_ONLY_ENV_VARS block in crates/server/src/env.rs").toBeDefined();
  const names: string[] = [];
  for (const match of block!.matchAll(/"([A-Z0-9_]+)"|([A-Z][A-Z0-9_]*)/gu)) {
    // A quoted name, or a bare constant (`DEV_PROFILE_IDS`, `DEV_STRICT`, `ENGINE_SECRET_KEY`,
    // `ENGINE_SECRET_KEYS_OLD`) whose value is its own name.
    const name = match[1] ?? match[2];
    if (name !== undefined) names.push(name);
  }
  expect(names.length).toBeGreaterThan(0);
  return names;
}

describe("#6821 the Worker's pass-through holds every container-read server setting", () => {
  it("passes every container-read server env name through or excludes it with a reason", () => {
    const passed = new Set<string>([...SERVER_VARS, ...SERVER_SECRETS]);
    const missing = serverOnlyEnvVars().filter((name) => !passed.has(name) && !Object.hasOwn(RUNTIME_ONLY, name));
    expect(
      missing,
      `crates/server/src/env.rs reads ${missing.join(", ")}, which containerEnv never sends: ` +
        "add each to SERVER_VARS or SERVER_SECRETS in apps/edge/src/routing.ts " +
        "(and to wrangler.jsonc's vars when it is not a secret), " +
        "or to RUNTIME_ONLY above with its reason",
    ).toEqual([]);
  });
});
