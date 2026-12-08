// `node scripts/refresh-weights.mjs [--runs N] [--dry-run]` (from e2e/, with `gh` signed in): refresh
// spec-weights.json, the seconds shard-specs.mjs deals the specs by, from what the daily super run
// (.github/workflows/super.yml) measured (#6015). It reads the last N completed super runs (WEIGHT_RUNS by
// default) that ran an `e2e (k/K)` or `e2e component (k/K)` job, takes each spec's Cypress "Duration" from
// the jobs' logs, and writes each spec's median over the runs where it passed: a failing spec's time is
// its timeouts and retry, not its length. A spec none of those runs measured keeps its old weight.
//
// It then prints the component shards' loads by the new weights, for COMPONENT_SHARDS and one more, next
// to the longest each shard's job took in those runs, against COMPONENT_SHARD_BUDGET_MIN: the shard count
// lives in two workflow lines (super.yml's `component` matrix and ci.yml's `e2e-component` matrix), which
// a person changes (CLAUDE.md, The night bot), so this says when that is due rather than doing it.
//
// The parsing is exported for apps/web/src/net/e2e-weights.test.ts.

import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { componentWeight, shardSpecs } from "./shard-specs.mjs";

/** How many super runs a refresh reads (#6015: "the last ten"). */
export const WEIGHT_RUNS = 10;
/** The component jobs' shard count today: super.yml's and ci.yml's matrices, which must match. */
export const COMPONENT_SHARDS = 3;
/** #6015: past this a component shard is due a fourth job; its timeout is 40 minutes. */
export const COMPONENT_SHARD_BUDGET_MIN = 25;
/** How many workflow runs one page of the runs listing asks for (GitHub's most). */
const RUNS_PAGE = 100;
/** How many pages of runs a refresh looks through for N runs with e2e jobs. */
const RUNS_PAGES = 3;
const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 3600;
const MS_PER_SECOND = 1000;

const HERE = dirname(fileURLToPath(import.meta.url));
const WEIGHTS_FILE = join(HERE, "spec-weights.json");
const COMPONENT_DIR = join(HERE, "..", "cypress/component");
const E2E_JOB = /^e2e \((\d+)\/(\d+)\)$/;
const COMPONENT_JOB = /^e2e component \((\d+)\/(\d+)\)$/;

/** Seconds in a Cypress "Duration" such as "1 minute, 5 seconds"; null when it names no unit it knows. */
export function durationSeconds(text) {
  const units = { hour: SECONDS_PER_HOUR, minute: SECONDS_PER_MINUTE, second: 1, ms: 1 / MS_PER_SECOND, millisecond: 1 / MS_PER_SECOND };
  let total = 0;
  let found = false;
  for (const [, amount, unit] of text.matchAll(/(\d+(?:\.\d+)?)\s*(hour|minute|millisecond|second|ms)s?\b/g)) {
    total += Number(amount) * units[unit];
    found = true;
  }
  return found ? total : null;
}

/** A job's log, timestamps and colours stripped, as `[{ spec, seconds, failed }]` in the order the specs ran. */
export function parseCypressLog(log) {
  const specs = [];
  let current = null;
  for (const raw of log.split("\n")) {
    // eslint-disable-next-line no-control-regex -- the log's ANSI colour codes are what this strips
    const line = raw.replace(/\u001b\[[0-9;]*m/g, "").replace(/^\d{4}-\d{2}-\d{2}T[\d:.]+Z ?/, "");
    const running = /^\s*Running:\s+(\S+\.cy\.tsx?)\s+\(\d+ of \d+\)/.exec(line);
    if (running !== null) {
      current = { spec: running[1], seconds: null, failed: false };
      specs.push(current);
      continue;
    }
    if (current === null) continue;
    const failing = /│\s*Failing:\s+(\d+)/.exec(line);
    if (failing !== null) current.failed = Number(failing[1]) > 0;
    const duration = /│\s*Duration:\s+(.+?)\s*│/.exec(line);
    if (duration !== null) current.seconds = durationSeconds(duration[1]);
  }
  return specs.filter((spec) => spec.seconds !== null);
}

/** The middle value (the mean of the two middle ones for an even count). */
export function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

/** The e2e weights' key: a spec's number prefix, as shard-specs.mjs's `specWeight` reads it. */
export function e2eKey(spec) {
  return spec.slice(0, 2);
}

/**
 * `measured` is `[{ spec, seconds, failed }]` over every run read; `old` is spec-weights.json's map. Each spec
 * measured passing gets its median in whole seconds (at least 1); the rest keep `old`'s. Keys come out sorted.
 */
export function refreshedWeights(measured, old, key = (spec) => spec) {
  const seconds = new Map();
  for (const { spec, seconds: s, failed } of measured) {
    if (failed) continue;
    const k = key(spec);
    seconds.set(k, [...(seconds.get(k) ?? []), s]);
  }
  const next = { ...old };
  for (const [k, values] of seconds) next[k] = Math.max(1, Math.round(median(values)));
  return Object.fromEntries(Object.entries(next).sort(([a], [b]) => (a < b ? -1 : 1)));
}

function gh(path) {
  return execFileSync("gh", ["api", path], { encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] });
}

function jobMinutes(job) {
  return (Date.parse(job.completed_at) - Date.parse(job.started_at)) / MS_PER_SECOND / SECONDS_PER_MINUTE;
}

function main() {
  const args = process.argv.slice(2);
  const runsAt = args.indexOf("--runs");
  const wanted = runsAt === -1 ? WEIGHT_RUNS : Number(args[runsAt + 1]);
  const dryRun = args.includes("--dry-run");
  if (!Number.isInteger(wanted) || wanted < 1) {
    process.stderr.write("usage: node scripts/refresh-weights.mjs [--runs N] [--dry-run]\n");
    process.exit(2);
  }
  const old = JSON.parse(readFileSync(WEIGHTS_FILE, "utf8"));
  const e2e = [];
  const component = [];
  const componentJobs = [];
  const read = [];
  for (let page = 1; page <= RUNS_PAGES && read.length < wanted; page += 1) {
    const runs = JSON.parse(gh(`repos/{owner}/{repo}/actions/workflows/super.yml/runs?status=completed&per_page=${RUNS_PAGE}&page=${page}`));
    for (const run of runs.workflow_runs) {
      if (read.length >= wanted) break;
      const jobs = JSON.parse(gh(`repos/{owner}/{repo}/actions/runs/${run.id}/jobs?per_page=${RUNS_PAGE}`)).jobs.filter(
        (job) => (E2E_JOB.test(job.name) || COMPONENT_JOB.test(job.name)) && ["success", "failure"].includes(job.conclusion),
      );
      if (jobs.length === 0) continue;
      read.push(run.id);
      process.stderr.write(`refresh-weights: run ${run.id} (${run.head_branch} at ${run.head_sha.slice(0, 7)}), ${jobs.length} jobs\n`);
      for (const job of jobs) {
        const specs = parseCypressLog(gh(`repos/{owner}/{repo}/actions/jobs/${job.id}/logs`));
        if (COMPONENT_JOB.test(job.name)) {
          component.push(...specs);
          componentJobs.push({ shards: Number(COMPONENT_JOB.exec(job.name)[2]), shard: Number(COMPONENT_JOB.exec(job.name)[1]), minutes: jobMinutes(job) });
        } else {
          e2e.push(...specs);
        }
      }
    }
  }
  if (read.length === 0) {
    process.stderr.write("refresh-weights: no super run with e2e jobs found\n");
    process.exit(1);
  }
  const next = {
    measured: `the median Cypress "Duration" of each spec that passed in super runs ${read.join(", ")}, by e2e/scripts/refresh-weights.mjs`,
    e2e: refreshedWeights(e2e, old.e2e, e2eKey),
    component: refreshedWeights(component, old.component),
  };
  if (dryRun) process.stdout.write(`${JSON.stringify(next, null, 2)}\n`);
  else writeFileSync(WEIGHTS_FILE, `${JSON.stringify(next, null, 2)}\n`);

  const specs = readdirSync(COMPONENT_DIR).filter((name) => name.endsWith(".cy.tsx"));
  const weight = (spec) => next.component[spec] ?? componentWeight(spec);
  for (const count of [COMPONENT_SHARDS, COMPONENT_SHARDS + 1]) {
    const loads = Array.from({ length: count }, (_, i) => shardSpecs(specs, i + 1, count, weight).reduce((sum, spec) => sum + weight(spec), 0));
    process.stdout.write(`component, ${count} shards by the new weights: ${loads.map((s) => `${(s / SECONDS_PER_MINUTE).toFixed(1)} min`).join(", ")} of Cypress time\n`);
  }
  for (let shard = 1; shard <= COMPONENT_SHARDS; shard += 1) {
    const minutes = componentJobs.filter((job) => job.shards === COMPONENT_SHARDS && job.shard === shard).map((job) => job.minutes);
    if (minutes.length === 0) continue;
    const longest = Math.max(...minutes);
    const over = longest > COMPONENT_SHARD_BUDGET_MIN ? `, past ${COMPONENT_SHARD_BUDGET_MIN} min` : "";
    process.stdout.write(`component job ${shard}/${COMPONENT_SHARDS}: longest ${longest.toFixed(1)} min, median ${median(minutes).toFixed(1)} min over ${minutes.length} runs${over}\n`);
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
