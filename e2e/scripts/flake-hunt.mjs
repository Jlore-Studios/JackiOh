// `node scripts/flake-hunt.mjs <spec> [--runs <n>] [--browser <name>] [--before-each <command>] [--stop-at-first]`
// (from e2e/, #6015): every spec `<spec>` names run `--runs` (RUNS) times, a Cypress process each, and its pass rate: how a daily
// failure is shown to be chance, a fix to hold (fifty of fifty), and a new spec to be ready (#6014).
//
// <spec> is a path, file name or number ("54") under cypress/e2e or cypress/component. A run passes only when Cypress
// exits 0 and no test needed its retry (cypress.config.ts), or the hunt would pass the failures it looks for. It
// starts nothing: serve the built client (and the server, for a networked spec) as README.md's Run section says.
//
// `--before-each` runs a shell command before every run and stops the hunt when it fails; a networked spec uses it to
// restart the server, whose in-memory counts outlive a reseed (CODE_TRIES_PER_ACCOUNT_PER_HOUR fails spec 54 on a
// 429 otherwise).
//
// Each run's evidence goes to `artifacts/flake-hunt/<spec>/run-<i>/` (E2E_ARTIFACTS), with `cypress.log` when it
// failed, one hunted spec after the other. Exit 1 when any run failed, 2 for no matching spec or a failed `--before-each`.

import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { option } from "./shard-specs.mjs";

/** How many times the spec runs: the count #6015's acceptance asks of a fixed flake. */
export const RUNS = 50;
/** The browser CI runs the specs on. */
export const BROWSER = "chrome";
const SPEC_DIR = "cypress/e2e";
const COMPONENT_DIR = "cypress/component";
const ARTIFACTS = "artifacts/flake-hunt";
const MAX_BUFFER = 256 * 1024 * 1024;

/** Cypress marks a test's first failed attempt, when a retry follows, with "(Attempt 1 of 2) the title". */
const RETRIED = /\(Attempt \d+ of \d+\) (.+)$/;
/** A failed test's title where Mocha lists the spec's tests, "    1) the title": its summary's "  1) the suite" is indented less. */
const FAILED_TITLE = /^\s{4,}\d+\) (.+)$/;

/** Every spec `name` means among `e2e` and `component` (file names), in build order: `{ path, component }` each; throws only when none match. */
export function resolveSpec(name, e2e, component) {
  const base = name.split("/").pop() ?? "";
  const matches = [
    ...e2e.filter((spec) => spec === base || (/^\d+$/.test(name) && spec.startsWith(`${name}-`))).map((spec) => ({ path: `${SPEC_DIR}/${spec}`, component: false })),
    ...component.filter((spec) => spec === base).map((spec) => ({ path: `${COMPONENT_DIR}/${spec}`, component: true })),
  ];
  if (matches.length === 0) {
    throw new Error(`"${name}" names ${String(matches.length)} specs`);
  }
  return matches;
}

/**
 * What one run came to: it passed only on exit 0 with no test retried; `failed` are the titles of the tests that
 * failed an attempt, the one a retry then passed among them.
 */
export function outcomeOf(status, output) {
  // eslint-disable-next-line no-control-regex -- the escape character is what a colour code starts with
  const lines = output.replace(/\u001b\[[0-9;]*m/g, "").split("\n");
  const retried = lines.some((line) => RETRIED.test(line));
  const titles = lines.map((line) => (RETRIED.exec(line) ?? FAILED_TITLE.exec(line))?.[1]?.trim());
  const failed = [...new Set(titles.filter((title) => title !== undefined))];
  return { passed: status === 0 && !retried, retried, failed };
}

/** The hunt's last lines: the pass rate, and each failing test with the runs it failed in. */
export function summary(spec, outcomes) {
  const passed = outcomes.filter((outcome) => outcome.passed).length;
  const share = outcomes.length === 0 ? 0 : Math.round((passed / outcomes.length) * 100);
  const lines = [`${spec}: ${String(passed)} of ${String(outcomes.length)} runs passed (${String(share)}%)`];
  const runsOf = new Map();
  outcomes.forEach((outcome, at) => {
    if (outcome.passed) return;
    for (const title of outcome.failed.length > 0 ? outcome.failed : ["(no failing test was named: see the run's cypress.log)"]) {
      runsOf.set(title, [...(runsOf.get(title) ?? []), at + 1]);
    }
  });
  for (const [title, runs] of runsOf) lines.push(`  failed in run ${runs.join(", ")}: ${title}`);
  return lines.join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const runs = Number(option(args, "--runs", String(RUNS)));
  const browser = option(args, "--browser", BROWSER);
  const beforeEach = option(args, "--before-each", null);
  const valued = ["--runs", "--browser", "--before-each"];
  const names = args.filter((arg, at) => !arg.startsWith("--") && !valued.includes(args[at - 1]));
  const stray = args.filter((arg) => arg.startsWith("--") && ![...valued, "--stop-at-first"].includes(arg));
  if (names.length !== 1 || stray.length > 0 || !Number.isInteger(runs) || runs < 1 || browser === undefined || beforeEach === undefined) {
    process.stderr.write(
      "usage: node scripts/flake-hunt.mjs <spec> [--runs <n>] [--browser <name>] [--before-each <command>] [--stop-at-first]\n",
    );
    process.exit(2);
  }
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  let specs;
  try {
    specs = resolveSpec(
      names[0],
      readdirSync(join(root, SPEC_DIR)).filter((name) => name.endsWith(".cy.ts")),
      readdirSync(join(root, COMPONENT_DIR)).filter((name) => name.endsWith(".cy.tsx")),
    );
  } catch (error) {
    process.stderr.write(`flake-hunt: ${error.message}\n`);
    process.exit(2);
  }

  let failed = false;
  let stopped = false;
  for (const spec of specs) {
    const file = spec.path.split("/").pop();
    rmSync(join(root, ARTIFACTS, file), { recursive: true, force: true });

    const outcomes = [];
    for (let run = 1; run <= runs; run += 1) {
      const artifacts = `${ARTIFACTS}/${file}/run-${String(run)}`;
      if (beforeEach !== null && spawnSync(beforeEach, { cwd: root, shell: true, stdio: "inherit" }).status !== 0) {
        process.stderr.write(`flake-hunt: \`${beforeEach}\` failed before run ${String(run)}\n`);
        process.exit(2);
      }
      const started = Date.now();
      const result = spawnSync(
        "pnpm",
        ["exec", "cypress", "run", ...(spec.component ? ["--component"] : []), "--browser", browser, "--spec", spec.path],
        { cwd: root, encoding: "utf8", maxBuffer: MAX_BUFFER, env: { ...process.env, E2E_ARTIFACTS: artifacts, E2E_KEEP_ASSETS: "1" } },
      );
      const output = `${result.stdout ?? ""}${result.stderr ?? ""}${result.error === undefined ? "" : `\n${String(result.error)}\n`}`;
      const outcome = outcomeOf(result.status, output);
      outcomes.push(outcome);
      if (!outcome.passed) {
        mkdirSync(join(root, artifacts), { recursive: true });
        writeFileSync(join(root, artifacts, "cypress.log"), output);
      }
      const seconds = String(Math.round((Date.now() - started) / 1000));
      const how = outcome.passed ? "passed" : outcome.retried && result.status === 0 ? "FAILED its first attempt" : "FAILED";
      process.stdout.write(`run ${String(run)}/${String(runs)}: ${how} (${seconds} s)${outcome.passed ? "" : `, kept in e2e/${artifacts}`}\n`);
      if (!outcome.passed && args.includes("--stop-at-first")) {
        stopped = true;
        break;
      }
    }
    process.stdout.write(`${summary(spec.path, outcomes)}\n`);
    if (!outcomes.every((outcome) => outcome.passed)) failed = true;
    if (stopped) break;
  }
  process.exit(failed ? 1 : 0);
}
