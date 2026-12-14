// @vitest-environment node
// #6012 #6077 #6078: the Pipeline route reads what three workflows write by name: spec-fold.yml's token check by its
// steps' names, and the data branch's files by their paths. A rename on either side fails here, not on the live tab.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { DATA_BRANCH, SPEC_FOLD_WORKFLOW, SUPER_LINES_DIR, TOKEN_REFUSED_STEP, TOKEN_STEP, WAITING_FILE } from "./worker/pipeline.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const read = (path: string): string => readFileSync(join(ROOT, path), "utf8");

describe("what the Pipeline route reads, as the workflows write it", () => {
  it("#6012 names spec-fold.yml's token check and the step that fails the run on a refusal", () => {
    const fold = read(`.github/workflows/${SPEC_FOLD_WORKFLOW}`);
    expect(fold).toContain(`      - name: ${TOKEN_STEP}\n`);
    expect(fold).toContain(`      - name: ${TOKEN_REFUSED_STEP}\n        if: always() && steps.token.outputs.refused == 'true'\n`);
    // The daily run is the scheduled one, on main.
    expect(fold).toMatch(/^ {2}schedule:\n/mu);
  });

  it("#6077 reads the month files super.yml's run-line job appends to", () => {
    const superYml = read(".github/workflows/super.yml");
    expect(superYml).toContain(`python3 .github/ci/pipeline_data.py lines "${SUPER_LINES_DIR}/$month.jsonl"`);
    expect(read("scripts/findings.py")).toContain('json.dumps({"date": day, "run": run, "commit": sha, "halves": halves, "gating": gating,');
  });

  it("#6078 reads the list spec-fold.yml puts on the data branch", () => {
    expect(read(`.github/workflows/${SPEC_FOLD_WORKFLOW}`)).toContain(`python3 .github/ci/pipeline_data.py put ${WAITING_FILE}`);
    expect(read(".github/ci/pipeline_data.py")).toContain(`BRANCH = "${DATA_BRANCH}"`);
  });
});
