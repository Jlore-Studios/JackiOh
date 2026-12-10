// `node scripts/flake-hunt.mjs <spec> [--runs <n>] [--browser <name>] [--before-each <command>] [--stop-at-first]`
// (from e2e/, #6015): one spec run `--runs` (RUNS) times, one Cypress process a run, and its pass rate. It is how
// a spec that failed a daily run by chance is shown to fail by chance, how its fix is shown to hold (fifty of
// fifty), and what a new spec is run through before it joins the suite (#6014).
//
// <spec> is a file under cypress/e2e or cypress/component, by its path, its file name or its number ("54"); a
// component spec runs with `--component`. A run passes only when Cypress exits 0 and no test needed a second
// attempt: the e2e block retries a failed test once (cypress.config.ts), and a hunt that let the retry pass would
// count the very failures it looks for as passes. The script starts nothing: an e2e spec needs the built client
// served, and a networked one the server, as README.md's Run section says and as CI serves them
// (`pnpm --dir apps/web build:e2e`, then `vite preview`); a component spec needs only the WASM module.
//
// `--before-each` is a shell command run before every run, and the hunt stops when it fails. A networked spec
// needs it to start the server afresh: CI boots one per job, and what a server counts in its memory outlives a
// reseed, so the tenth lobby a fixture account enters in an hour is its last (CODE_TRIES_PER_ACCOUNT_PER_HOUR)
// and every later run of spec 54 fails on a 429 that says nothing of the spec.
//
// Every run keeps its evidence apart (README.md, E2E_ARTIFACTS): `artifacts/flake-hunt/<spec>/run-<i>/`, with
// the run's whole output as `cypress.log` beside its screenshots when it failed. The exit code is 1 when any run
// failed, 2 for a spec it cannot find or a `--before-each` that failed.

import { spawnSync } from "node:child_process";
import { mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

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

/** The one spec `name` means among `e2e` and `component` (file names): `{ path, component }`; throws on none or several. */
export function resolveSpec(name, e2e, component) {
  const base = name.split("/").pop() ?? "";
  const matches = [
    ...e2e.filter((spec) => spec === base || (/^\d+$/.test(name) && spec.startsWith(`${name}-`))).map((spec) => ({ path: `${SPEC_DIR}/${spec}`, component: false })),
    ...component.filter((spec) => spec === base).map((spec) => ({ path: `${COMPONENT_DIR}/${spec}`, component: true })),
  ];
  if (matches.length !== 1) {
    throw new Error(`"${name}" names ${String(matches.length)} specs${matches.length > 0 ? `: ${matches.map((match) => match.path).join(", ")}` : ""}`);
  }
  return matches[0];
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

function option(args, name, fallback) {
  const at = args.indexOf(name);
  return at === -1 ? fallback : args[at + 1];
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
  let spec;
  try {
    spec = resolveSpec(
      names[0],
      readdirSync(join(root, SPEC_DIR)).filter((name) => name.endsWith(".cy.ts")),
      readdirSync(join(root, COMPONENT_DIR)).filter((name) => name.endsWith(".cy.tsx")),
    );
  } catch (error) {
    process.stderr.write(`flake-hunt: ${error.message}\n`);
    process.exit(2);
  }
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
    if (!outcome.passed && args.includes("--stop-at-first")) break;
  }
  process.stdout.write(`${summary(spec.path, outcomes)}\n`);
  process.exit(outcomes.every((outcome) => outcome.passed) ? 0 : 1);
}
