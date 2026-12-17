// `node scripts/refresh-weights.mjs [--runs <n>] [--branch <name>] [--shards <K>] [--write]` (from e2e/, #6015):
// shard-specs.mjs's WEIGHTS and COMPONENT_WEIGHTS as the last super runs measured them. Through `gh api` it reads
// the job logs of the last `--runs` (RUNS) completed super.yml runs on `--branch` (BRANCH) and prints both tables:
// each spec's Cypress "Duration", the median of the runs it passed in, rounded up to whole seconds. It also prints
// what the component job's shards would take with `--shards` (super-limits.toml's count) and one more, against
// COMPONENT_SHARD_LIMIT_S, and each run's slowest shard dealt this way: whether the job needs another shard.
// `--write` puts the tables into shard-specs.mjs and rewrites each table's delimited provenance block from the runs
// read: both blocks get the one same text, which `provenanceDrift` (#7845) holds them to.
//
// An unmeasured spec keeps its weight; a component spec under COMPONENT_LISTED_FROM_S is left out and counts the
// default. Two e2e specs sharing a number (56) share its key, at the slower one's time.

import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { componentWeight, shardSpecs, specWeight } from "./shard-specs.mjs";

/** How many super runs are read. */
export const RUNS = 10;
/** The branch whose super runs gate production (scripts/promote-staging.sh). */
export const BRANCH = "_staging";
/** A component spec is listed in COMPONENT_WEIGHTS from this many seconds, as its comment says. */
export const COMPONENT_LISTED_FROM_S = 30;
/** #6015: seconds a component shard may take, its job's setup and the dev server's first compile included. */
export const COMPONENT_SHARD_LIMIT_S = 25 * 60;
/** The super run's limits, whose `shards.component` is how many jobs its `component` job deals the specs over (#6079), from e2e/. */
const SUPER_LIMITS = "../scripts/super-limits.toml";
/** Columns a table's line may fill. */
const TABLE_WIDTH = 118;
const GH_MAX_BUFFER = 256 * 1024 * 1024;

const E2E_JOB = /^e2e \(\d+\/\d+\)$/;
const COMPONENT_JOB = /^e2e component \(\d+\/\d+\)$/;
const UNIT_SECONDS = { hour: 3600, minute: 60, second: 1 };

/** A log line without its colours and its GitHub timestamp. */
function plain(line) {
  // eslint-disable-next-line no-control-regex -- the escape character is what a colour code starts with
  return line.replace(/\u001b\[[0-9;]*m/g, "").replace(/^\S+Z /, "");
}

/** Cypress's "3 minutes, 35 seconds", "25 seconds" or "385ms", in seconds; undefined for anything else. */
export function parseDuration(text) {
  const ms = /^(\d+)\s*ms$/.exec(text.trim());
  if (ms !== null) return Number(ms[1]) / 1000;
  let seconds = 0;
  let parts = 0;
  for (const part of text.split(",")) {
    const match = /^\s*(\d+)\s+(hour|minute|second)s?\s*$/.exec(part);
    if (match === null) return undefined;
    seconds += Number(match[1]) * UNIT_SECONDS[match[2]];
    parts += 1;
  }
  return parts === 0 ? undefined : seconds;
}

/** One `{ spec, seconds, failed }` for each "(Results)" box of a Cypress run's log: a spec the job never finished has none. */
export function specDurations(log) {
  const found = [];
  let failed;
  let seconds;
  for (const raw of log.split("\n")) {
    const field = /│\s*(Failing|Duration|Spec Ran):\s+(.*?)\s*│?\s*$/.exec(plain(raw));
    if (field === null) continue;
    if (field[1] === "Failing") failed = Number(field[2]) > 0;
    else if (field[1] === "Duration") seconds = parseDuration(field[2]);
    else {
      if (seconds !== undefined && failed !== undefined) found.push({ spec: field[2], seconds, failed });
      failed = undefined;
      seconds = undefined;
    }
  }
  return found;
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/** Spec -> whole seconds: the median of the samples in which it passed, of all of them when it never did. */
export function measure(samples) {
  const bySpec = new Map();
  for (const sample of samples) bySpec.set(sample.spec, [...(bySpec.get(sample.spec) ?? []), sample]);
  const measured = new Map();
  for (const [spec, all] of bySpec) {
    const passed = all.filter((sample) => !sample.failed);
    measured.set(spec, Math.max(1, Math.ceil(median((passed.length > 0 ? passed : all).map((sample) => sample.seconds)))));
  }
  return measured;
}

/** WEIGHTS' entries, `[prefix, seconds]` in order: each e2e spec in `every` by its two digits, measured or as it stands. */
export function e2eEntries(every, measured) {
  const entries = new Map();
  for (const spec of [...every].sort()) {
    const prefix = spec.slice(0, 2);
    entries.set(prefix, Math.max(entries.get(prefix) ?? 0, measured.get(spec) ?? specWeight(spec)));
  }
  return [...entries];
}

/** COMPONENT_WEIGHTS' entries, `[file, seconds]` in order: each component spec in `every` at COMPONENT_LISTED_FROM_S or more. */
export function componentEntries(every, measured) {
  return [...every]
    .sort()
    .map((spec) => [spec, measured.get(spec) ?? componentWeight(spec)])
    .filter(([, seconds]) => seconds >= COMPONENT_LISTED_FROM_S);
}

/** `const <name> = { … };` as shard-specs.mjs writes it: entries in order, as many to a line as fit TABLE_WIDTH. */
export function renderTable(name, entries) {
  const lines = [];
  let line = " ";
  for (const [key, seconds] of entries) {
    const entry = ` ${JSON.stringify(key)}: ${String(seconds)},`;
    if (line.length + entry.length > TABLE_WIDTH && line !== " ") {
      lines.push(line);
      line = " ";
    }
    line += entry;
  }
  if (line !== " ") lines.push(line);
  return `const ${name} = {\n${lines.join("\n")}\n};`;
}

/** `source` with its `const <name> = { … };` replaced by `table`; throws when it holds none or more than one. */
export function replaceTable(source, name, table) {
  const pattern = new RegExp(`^const ${name} = \\{\\n[^}]*\\n\\};$`, "gm");
  const found = source.match(pattern) ?? [];
  if (found.length !== 1) throw new Error(`${String(found.length)} tables named ${name} in shard-specs.mjs, expected 1`);
  return source.replace(pattern, () => table);
}

/**
 * The provenance fragment for the runs `--write` read: `over the <n> super runs on `<branch>` from <first-id>
 * (<YYYY-MM-DD>) to <last-id> (<YYYY-MM-DD>)`, sorted oldest to newest (`createdAt` or `created_at`). Throws when
 * no runs were read.
 */
export function renderProvenance(runInfos, branch) {
  const runs = [...(runInfos ?? [])];
  if (runs.length === 0) throw new Error("no runs read: refusing to stamp provenance");
  if (typeof branch !== "string" || branch.length === 0) throw new Error("no branch: refusing to stamp provenance");
  const sorted = runs.map((run) => ({ id: String(run.id), createdAt: String(run.createdAt ?? run.created_at ?? "") }));
  for (const run of sorted) {
    if (!/^\d+$/.test(run.id)) throw new Error(`run ${run.id} has no numeric id: refusing to stamp provenance`);
    if (!/^\d{4}-\d{2}-\d{2}/.test(run.createdAt)) {
      throw new Error(`run ${run.id} has no created_at date: refusing to stamp provenance`);
    }
  }
  sorted.sort((a, b) => Number(a.id) - Number(b.id));
  const first = sorted[0];
  const last = sorted[sorted.length - 1];
  return `over the ${String(sorted.length)} super runs on \`${branch}\` from ${first.id} (${first.createdAt.slice(0, 10)}) to ${last.id} (${last.createdAt.slice(0, 10)})`;
}

/**
 * `source` with the inner lines of `name`'s `[<name> provenance begin]` … `[<name> provenance end]` block replaced
 * by `provenance`; the markers and everything outside them stay byte-identical. Throws unless there is exactly one
 * begin and one end, in order.
 */
export function replaceProvenance(source, name, provenance) {
  const lines = source.split("\n");
  const [begin, end] = provenanceBlock(lines, name, "stamp");
  const body = String(provenance)
    .split("\n")
    .map((line) => ` * ${line}`);
  return [...lines.slice(0, begin + 1), ...body, ...lines.slice(end)].join("\n");
}

/** The line numbers of `name`'s provenance begin and end markers in `lines`, one each and in order, else a throw. */
function provenanceBlock(lines, name, verb) {
  const beginAt = [];
  const endAt = [];
  lines.forEach((line, at) => {
    if (line.includes(`[${name} provenance begin]`)) beginAt.push(at);
    if (line.includes(`[${name} provenance end]`)) endAt.push(at);
  });
  if (beginAt.length !== 1 || endAt.length !== 1) {
    throw new Error(`${String(beginAt.length)} begins and ${String(endAt.length)} ends named ${name}, expected 1 each`);
  }
  if (!(beginAt[0] < endAt[0])) throw new Error(`[${name} provenance begin] sits past its end: refusing to ${verb} provenance`);
  return [beginAt[0], endAt[0]];
}

/**
 * #7845: the text inside `name`'s provenance block in `source`, its ` * ` line prefixes stripped, lines joined with a
 * newline: what `replaceProvenance` stamped. Throws on a missing, misplaced or empty block.
 */
export function readProvenance(source, name) {
  const lines = source.split("\n");
  const [begin, end] = provenanceBlock(lines, name, "read");
  const body = lines
    .slice(begin + 1, end)
    .map((line) => line.replace(/^\s*\* ?/, "").trim())
    .join("\n")
    .trim();
  if (body.length === 0) throw new Error(`the ${name} provenance block is empty`);
  return body;
}

/**
 * #7845: `--write` stamps WEIGHTS and COMPONENT_WEIGHTS with one provenance, so two that differ in `source` mean a
 * partial refresh: the message saying so (both provenances and the fix), or undefined when they agree. It compares
 * the two blocks to each other, never to a date, and calls nothing.
 */
export function provenanceDrift(source) {
  const weights = readProvenance(source, "WEIGHTS");
  const component = readProvenance(source, "COMPONENT_WEIGHTS");
  if (weights === component) return undefined;
  return (
    "shard-specs.mjs's WEIGHTS and COMPONENT_WEIGHTS name different super runs, a partial refresh:\n" +
    `  WEIGHTS: ${weights}\n` +
    `  COMPONENT_WEIGHTS: ${component}\n` +
    "Rerun `node scripts/refresh-weights.mjs --write` (from e2e/) to measure and stamp both together."
  );
}

/** The super run's component shards: `component` under `[shards]` in scripts/super-limits.toml's text. */
export function limitsShards(limits, name) {
  const table = /^\[shards\]$([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(limits);
  const count = table === null ? null : new RegExp(`^${name} = (\\d+)$`, "m").exec(table[1]);
  if (count === null) throw new Error(`no ${name} under [shards]`);
  return Number(count[1]);
}

/** How many shards the job `job` of a workflow's text runs: the length of its matrix's `shard` list. */
export function shardCount(workflow, job) {
  const from = workflow.search(new RegExp(`^  ${job}:$`, "m"));
  const shard = from === -1 ? null : /^\s+shard: \[([0-9, ]+)\]$/m.exec(workflow.slice(from));
  if (shard === null) throw new Error(`no shard matrix under the job ${job}`);
  return shard[1].split(",").length;
}

/** Each of `count` shards' seconds: its specs' (as `seconds` gives them) and the job's `overhead`. */
export function shardLoads(every, count, weight, seconds, overhead) {
  return Array.from({ length: count }, (_unused, at) =>
    shardSpecs(every, at + 1, count, weight).reduce((sum, spec) => sum + seconds(spec), overhead),
  );
}

function gh(path, jq) {
  return execFileSync("gh", ["api", path, ...(jq === undefined ? [] : ["--jq", jq])], {
    encoding: "utf8",
    maxBuffer: GH_MAX_BUFFER,
    stdio: ["ignore", "pipe", "inherit"],
  });
}

function minutes(seconds) {
  return `${String(Math.floor(seconds / 60))}m ${String(Math.round(seconds % 60)).padStart(2, "0")}s`;
}

function option(args, name, fallback) {
  const at = args.indexOf(name);
  return at === -1 ? fallback : args[at + 1];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const runsWanted = Number(option(args, "--runs", String(RUNS)));
  const branch = option(args, "--branch", BRANCH);
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const shards = Number(option(args, "--shards", String(limitsShards(readFileSync(join(root, SUPER_LIMITS), "utf8"), "component"))));
  const known = ["--runs", "--branch", "--shards", "--write"];
  const stray = args.filter((arg, at) => !known.includes(arg) && !known.slice(0, 3).includes(args[at - 1]));
  if (stray.length > 0 || !Number.isInteger(runsWanted) || runsWanted < 1 || !Number.isInteger(shards) || shards < 1 || branch === undefined) {
    process.stderr.write("usage: node scripts/refresh-weights.mjs [--runs <n>] [--branch <name>] [--shards <K>] [--write]\n");
    process.exit(2);
  }
  const repo = process.env.GITHUB_REPOSITORY ?? "{owner}/{repo}";
  const runs = gh(
    `repos/${repo}/actions/workflows/super.yml/runs?branch=${encodeURIComponent(branch)}&status=completed&per_page=${String(runsWanted)}`,
    '.workflow_runs[] | "\\(.id) \\(.head_sha[0:7]) \\(.created_at) \\(.conclusion)"',
  )
    .split("\n")
    .filter((line) => line !== "");

  const samples = { e2e: [], component: [] };
  /** Each component job's seconds outside its specs: the setup, the dev server's first compile and the uploads. */
  const overheads = [];
  /** Each run's own component times, `[run, spec -> seconds]`, whatever a spec's outcome was. */
  const ownTimes = [];
  for (const run of runs) {
    const [id] = run.split(" ");
    const own = new Map();
    ownTimes.push([run, own]);
    const jobs = gh(
      `repos/${repo}/actions/runs/${id}/jobs?per_page=100`,
      '.jobs[] | "\\(.id)\\t\\(.conclusion)\\t\\(.started_at)\\t\\(.completed_at)\\t\\(.name)"',
    )
      .split("\n")
      .filter((line) => line !== "")
      .map((line) => line.split("\t"));
    let read = 0;
    for (const [jobId, conclusion, startedAt, completedAt, name] of jobs) {
      const kind = E2E_JOB.test(name) ? "e2e" : COMPONENT_JOB.test(name) ? "component" : undefined;
      if (kind === undefined || conclusion === "skipped") continue;
      let found;
      try {
        found = specDurations(gh(`repos/${repo}/actions/jobs/${jobId}/logs`));
      } catch {
        // A job with no log left (it never started, or its log expired) measured nothing.
        continue;
      }
      samples[kind].push(...found);
      read += 1;
      if (kind === "component") for (const sample of found) own.set(sample.spec, sample.seconds);
      if (kind === "component" && conclusion === "success") {
        const took = (Date.parse(completedAt) - Date.parse(startedAt)) / 1000;
        overheads.push(took - found.reduce((sum, sample) => sum + sample.seconds, 0));
      }
    }
    process.stderr.write(`run ${run}: ${String(read)} e2e and component job logs\n`);
  }

  const everyE2e = readdirSync(join(root, "cypress/e2e")).filter((name) => name.endsWith(".cy.ts"));
  const everyComponent = readdirSync(join(root, "cypress/component")).filter((name) => name.endsWith(".cy.tsx"));
  const e2e = measure(samples.e2e);
  const component = measure(samples.component);
  const weights = renderTable("WEIGHTS", e2eEntries(everyE2e, e2e));
  const componentWeights = renderTable("COMPONENT_WEIGHTS", componentEntries(everyComponent, component));
  const unmeasured = [...everyE2e.filter((spec) => !e2e.has(spec)), ...everyComponent.filter((spec) => !component.has(spec))];
  process.stdout.write(`${weights}\n\n${componentWeights}\n`);
  if (unmeasured.length > 0) process.stderr.write(`no run measured, so each keeps its weight: ${unmeasured.join(", ")}\n`);

  // The shards as the new table would deal them, timed by what each spec measured, not by its table weight. A
  // spec the new table leaves out counts the default, which is what shard-specs.mjs gives a name it does not list.
  const listed = new Map(componentEntries(everyComponent, component));
  const dealt = (spec) => listed.get(spec) ?? componentWeight("");
  const took = (spec) => component.get(spec) ?? componentWeight(spec);
  const overhead = overheads.length === 0 ? 0 : Math.ceil(median(overheads));
  process.stderr.write(`a component job outside its specs: ${minutes(overhead)} (the median of ${String(overheads.length)} jobs that passed)\n`);
  for (const count of [shards, shards + 1]) {
    const loads = shardLoads(everyComponent, count, dealt, took, overhead);
    const over = loads.some((load) => load > COMPONENT_SHARD_LIMIT_S);
    process.stderr.write(
      `component, ${String(count)} shards: ${loads.map(minutes).join(", ")}: ${over ? "over" : "within"} ${minutes(COMPONENT_SHARD_LIMIT_S)}\n`,
    );
    // The same deal on each run's own times: a spec that run never finished counts its median.
    const slowest = ownTimes
      .filter(([, own]) => own.size > 0)
      .map(([run, own]) => [run, Math.max(...shardLoads(everyComponent, count, dealt, (spec) => own.get(spec) ?? took(spec), overhead))]);
    const past = slowest.filter(([, load]) => load > COMPONENT_SHARD_LIMIT_S);
    process.stderr.write(
      `  each run's slowest shard, dealt this way: ${slowest.map(([run, load]) => `${run.split(" ")[1]} ${minutes(load)}`).join(", ")}\n` +
        `  ${String(past.length)} of ${String(slowest.length)} runs past ${minutes(COMPONENT_SHARD_LIMIT_S)}\n`,
    );
  }

  if (args.includes("--write")) {
    if (runs.length === 0) {
      process.stderr.write("no completed super runs read: refusing to stamp provenance\n");
      process.exit(1);
    }
    const runInfos = runs.map((run) => {
      const [id, , createdAt] = run.split(" ");
      return { id, createdAt };
    });
    const provenance = renderProvenance(runInfos, branch);
    const path = join(root, "scripts/shard-specs.mjs");
    const source = readFileSync(path, "utf8");
    const tables = replaceTable(replaceTable(source, "WEIGHTS", weights), "COMPONENT_WEIGHTS", componentWeights);
    writeFileSync(path, replaceProvenance(replaceProvenance(tables, "WEIGHTS", provenance), "COMPONENT_WEIGHTS", provenance));
    process.stderr.write(`wrote WEIGHTS and COMPONENT_WEIGHTS and their provenance (${provenance}) into scripts/shard-specs.mjs\n`);
  }
}
