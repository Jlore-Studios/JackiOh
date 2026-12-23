// @vitest-environment node
// #6012 #6077 #6078 #8881: the Pipeline route reads workflows' step names, data-branch paths and alert titles; a rename
// or a new alert title fails here.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import {
  ALERT_TITLES,
  DATA_BRANCH,
  SPEC_FOLD_WORKFLOW,
  SUPER_LINES_DIR,
  TOKEN_REFUSED_STEP,
  TOKEN_STEP,
  WAITING_FILE,
} from "./worker/pipeline.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const read = (path: string): string => readFileSync(join(ROOT, path), "utf8");

/** A quoted alert title under a key ending in `TITLE`; it closes on the quote it opened with, as titles hold apostrophes. */
const ALERT_TITLE = /TITLE *[:=] *(["'])((?:CI|Gather|Win rates): (?:(?!\1).)*)\1/gu;
const titlesIn = (file: string): { file: string; title: string }[] =>
  Array.from(read(file).matchAll(ALERT_TITLE), (match) => ({ file, title: match[2] ?? "" }));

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

  it("#8881 lists every alert title the workflows open", () => {
    const workflows = readdirSync(join(ROOT, ".github/workflows")).flatMap((name) => titlesIn(`.github/workflows/${name}`));
    // owner-check.yml's title is set in the script it runs.
    const script = titlesIn(".github/ci/owner_check.py");
    expect(workflows).not.toEqual([]);
    expect(script).not.toEqual([]);
    const missing = [...workflows, ...script].filter(({ title }) => !ALERT_TITLES.includes(title));
    expect(missing.map(({ file, title }) => `${file}: ${title}`)).toEqual([]);
  });
});
