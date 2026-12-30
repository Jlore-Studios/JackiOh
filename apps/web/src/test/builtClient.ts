// The built client the build-dependent tests read, `apps/web/dist` (#3499): what a player downloads, which no source
// scan sees whole. Locally those tests skip without a build; ci.yml's `web (client build)` runs them on the client it
// has just built with JACKIOH_BUILT_CLIENT=1, where a missing build throws here and fails their files. #9618 moved the
// unit shards off the job that builds, and for two days every one of these tests skipped in CI unseen.

import { existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const BUILT = join(dirname(fileURLToPath(import.meta.url)), "../../dist");

const built = existsSync(join(BUILT, "index.html"));

if (!built && process.env.JACKIOH_BUILT_CLIENT === "1") {
  throw new Error(`JACKIOH_BUILT_CLIENT=1 asks for a built client and ${BUILT} holds none: run \`pnpm --dir apps/web build:e2e\` first`);
}

/** For `skipIf`: there is no build here, and none was promised. */
export const NO_BUILD = !built;
