// .github/workflows/sweep.yml's "the shards, merged" step, run as its job runs it (`bash -e`, the default
// shell for a step with no `shell:`, under the step's own `set -uo pipefail`) over stand-in shard files and
// a stand-in `jackioh` that only writes a report. Sweep run 38 (#5223, the Felinors vs Humans set's first
// sweep of record) finished both passes on every shard and then died in this step with no word: with no
// card cut short, `grep .` found nothing and exited 1, which `pipefail` and `-e` turned into the step's end.

import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const WORKFLOW = readFileSync(join(ROOT, ".github/workflows/sweep.yml"), "utf8");
const STEP = "the shards, merged";
/** The indent of a step's `run: |` block in the workflow. */
const RUN_INDENT = 10;

/** The step's `run: |` script, its block indent taken off. */
function stepScript(name: string): string {
  const lines = WORKFLOW.split("\n");
  const start = lines.findIndex((line) => line.trim() === `- name: ${name}`);
  if (start < 0) throw new Error(`sweep.yml has no step named "${name}"`);
  const run = lines.findIndex((line, at) => at > start && line.trim() === "run: |");
  if (run < 0) throw new Error(`"${name}" has no run block`);
  const body: string[] = [];
  for (const line of lines.slice(run + 1)) {
    if (line.trim() !== "" && !line.startsWith(" ".repeat(RUN_INDENT))) break;
    body.push(line.slice(RUN_INDENT));
  }
  return `${body.join("\n")}\n`;
}

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

type Merged = { status: number | null; stdout: string; out: string; summary: string };

/** Runs the step over `ids`, every one with both passes' files unless `missing` drops one, and `cut` lists. */
function merge(ids: readonly string[], cut: readonly string[] = [], missing: readonly string[] = []): Merged {
  const root = mkdtempSync(join(tmpdir(), "sweep-merge-"));
  roots.push(root);
  const out = join(root, "sweep");
  mkdirSync(out);
  for (const id of ids) {
    if (!missing.includes(id)) writeFileSync(join(out, `p1-${id}.jsonl`), "{}\n");
    writeFileSync(join(out, `p2-${id}.jsonl`), "{}\n");
  }
  if (cut.length > 0) writeFileSync(join(out, "cut-p1-0"), `${cut.join("\n")}\n`);
  for (const pass of ["p1", "p2"]) writeFileSync(join(out, `times-${pass}-0`), "from=3600\nto=7200\nmachine=stand-in\n");
  const jackioh = join(root, "jackioh");
  writeFileSync(jackioh, '#!/bin/bash\necho "Run of the stand-in over $# files"\necho "files: $*"\n');
  chmodSync(jackioh, 0o755);
  const script = join(root, "step.sh");
  writeFileSync(script, stepScript(STEP));
  const summary = join(root, "summary");
  const result = spawnSync("bash", ["--noprofile", "--norc", "-e", script], {
    encoding: "utf8",
    env: {
      ...process.env,
      RUNNER_TEMP: root,
      IDS: ids.join(" "),
      SWEEP_CARD_MINUTES: "90",
      GITHUB_STEP_SUMMARY: summary,
    },
  });
  return {
    status: result.status,
    stdout: result.stdout,
    out,
    summary: existsSync(summary) ? readFileSync(summary, "utf8") : "",
  };
}

describe("sweep.yml's shard merge (#5223)", () => {
  it("#5223 with every card through both passes and none cut, it writes the report and passes", () => {
    const merged = merge(["felinorsvshumans-001", "felinorsvshumans-002"]);
    expect(merged.status, merged.stdout).toBe(0);
    const report = readFileSync(join(merged.out, "report.md"), "utf8");
    expect(report).toContain("Run of the stand-in over 6 files");
    expect(merged.summary).toContain("Run of the stand-in");
    expect(existsSync(join(merged.out, "cut")), "no cut list when none was cut").toBe(false);
  });

  it("#5223 a card a shard cut, or with a pass's file missing, is left out with a warning, and the rest report", () => {
    const merged = merge(["felinorsvshumans-001", "felinorsvshumans-002", "felinorsvshumans-003"], ["felinorsvshumans-002"], ["felinorsvshumans-003"]);
    expect(merged.status, merged.stdout).toBe(0);
    expect(merged.stdout).toContain("::warning::cut short");
    expect(merged.stdout).toContain("felinorsvshumans-002 felinorsvshumans-003");
    expect(existsSync(join(merged.out, "p2-felinorsvshumans-002.jsonl"))).toBe(false);
    const report = readFileSync(join(merged.out, "report.md"), "utf8");
    expect(report).toContain("Run of the stand-in over 4 files");
    expect(report).toContain("p1-felinorsvshumans-001.jsonl");
  });

  it("#5223 with no card through both passes it fails, saying so", () => {
    const merged = merge(["felinorsvshumans-001"], ["felinorsvshumans-001"]);
    expect(merged.status).toBe(1);
    expect(merged.stdout).toContain("::error::no card finished both passes");
  });
});
