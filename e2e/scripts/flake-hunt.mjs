// `node scripts/flake-hunt.mjs [--component] [--runs N] [--only <title text>] [--browser chrome] <spec>` (from e2e/):
// run one spec N times (FLAKE_HUNT_RUNS by default) in one Cypress run and report its pass rate (#6015). A
// flaky spec is a bug to fix where it lives, never a retry (rule 12), and this is how a fix shows it holds:
// fifty runs, all passing, on a built client as CI serves it (`.github/actions/e2e-shard`: `vite preview`
// of `build:e2e`, a release `jackioh-server` with E2E=1). #6014 runs it on a new spec before it lands.
//
// Every run is a copy of the spec beside it (`.flake-hunt-<n>-<spec>`, so its relative imports hold), all
// in one `cypress run`: one browser launch, and each copy a fresh spec as a shard plays it. `retries` is 0,
// so a run that the e2e config's one retry would hide counts as the failure it is. `--only` keeps the
// tests whose title holds the text (the others become `it.skip`), for a slow spec with one racy test;
// the report says it was used, since then only those tests are proven. The copies are removed afterwards,
// whatever the outcome. Exits 0 only when every run passed.

import { readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** How many runs make the proof #6015's acceptance asks for. */
export const FLAKE_HUNT_RUNS = 50;
/** The prefix of the copies (`.gitignore`d), by which the cleanup and a crashed run's next start find them. */
export const COPY_PREFIX = ".flake-hunt-";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SPEC_DIRS = { e2e: "cypress/e2e", component: "cypress/component" };

/** The spec's text with every `it(` whose title lacks `only` turned into `it.skip(`; throws when none holds it. */
export function keepOnly(source, only) {
  let kept = 0;
  const out = source.replace(/(^|[^.\w])it\((\s*)(["'`])((?:\\.|(?!\3).)*)\3/gm, (whole, lead, space, quote, title) => {
    if (title.includes(only)) {
      kept += 1;
      return whole;
    }
    return `${lead}it.skip(${space}${quote}${title}${quote}`;
  });
  if (kept === 0) throw new Error(`no test title holds "${only}"`);
  return out;
}

/** `{ component, runs, only, browser, spec }` from the command line; throws on a malformed one. */
export function parseArgs(argv) {
  const options = { component: false, runs: FLAKE_HUNT_RUNS, only: null, browser: "chrome", spec: null };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--component") options.component = true;
    else if (arg === "--runs") options.runs = Number(argv[++i]);
    else if (arg === "--only") options.only = argv[++i] ?? null;
    else if (arg === "--browser") options.browser = argv[++i] ?? "chrome";
    else if (options.spec === null && !arg.startsWith("--")) options.spec = arg;
    else throw new Error(`unknown argument ${arg}`);
  }
  if (options.spec === null) throw new Error("name a spec");
  if (!Number.isInteger(options.runs) || options.runs < 1) throw new Error("--runs takes a whole number of at least 1");
  if (options.only === "") throw new Error("--only takes a title's text");
  return options;
}

function removeCopies(dir) {
  for (const name of readdirSync(dir)) if (name.startsWith(COPY_PREFIX)) rmSync(join(dir, name));
}

async function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(
      `flake-hunt: ${error.message}\nusage: node scripts/flake-hunt.mjs [--component] [--runs N] [--only <title text>] [--browser chrome] <spec>\n`,
    );
    process.exit(2);
  }
  const dir = join(ROOT, options.component ? SPEC_DIRS.component : SPEC_DIRS.e2e);
  const name = basename(options.spec);
  const source = readFileSync(join(dir, name), "utf8");
  const text = options.only === null ? source : keepOnly(source, options.only);
  removeCopies(dir);
  const copies = Array.from({ length: options.runs }, (_, n) => join(dir, `${COPY_PREFIX}${String(n + 1).padStart(3, "0")}-${name}`));
  for (const copy of copies) writeFileSync(copy, text);
  const { default: cypress } = await import("cypress");
  let result;
  try {
    result = await cypress.run({
      project: ROOT,
      testingType: options.component ? "component" : "e2e",
      browser: options.browser,
      spec: copies.join(","),
      config: { retries: 0 },
      quiet: true,
    });
  } finally {
    removeCopies(dir);
  }
  if (result.status === "failed") {
    process.stderr.write(`flake-hunt: Cypress could not run (${result.message})\n`);
    process.exit(1);
  }
  const failed = [];
  for (const run of result.runs) {
    if (run.stats.failures > 0 || run.stats.passes === 0) {
      const titles = run.tests.filter((test) => test.state === "failed").map((test) => test.title.join(" > "));
      const errors = run.tests.filter((test) => test.state === "failed").map((test) => test.displayError?.split("\n")[0] ?? "");
      failed.push({ copy: basename(run.spec.name), titles, errors });
    }
  }
  const missing = options.runs - result.runs.length;
  const passed = result.runs.length - failed.length;
  const scope = options.only === null ? "every test" : `only the tests titled "${options.only}"`;
  process.stdout.write(`flake-hunt: ${name}, ${scope}: ${passed} of ${options.runs} runs passed\n`);
  for (const { copy, titles, errors } of failed) {
    process.stdout.write(`  ✖ ${copy}\n`);
    titles.forEach((title, i) => process.stdout.write(`      ${title}\n        ${errors[i]}\n`));
  }
  if (missing > 0) process.stdout.write(`  ${missing} runs never ran\n`);
  process.exit(passed === options.runs ? 0 : 1);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
