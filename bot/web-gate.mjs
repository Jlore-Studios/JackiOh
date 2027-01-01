// The night bot's `web tests` gate (.harness/config.json, .squishy/config.json, #8277): the web's unit tests a
// change can affect, on the WebAssembly module they load, inside one runner's minutes. CI's shards run every one.
//
//   node bot/web-gate.mjs <base>          runs it for `<base>...HEAD` and the work tree
//   node bot/web-gate.mjs --list <file>…  prints the tests a change to those files selects, one a line
//
// What it runs, and never less than `vitest run --changed <base>` but for a language's words (below):
//   - each test whose module graph reaches a changed file, by Vitest's own `--changed` rule: every test when a file
//     the Vitest configs or `src/test/setup.ts` import changed;
//   - each test that names a changed file, for one it reads by its path (`readSheet("src/game/board.css")`), which
//     no module graph holds;
//   - each test that walks the source tree, when a file the tree holds changed (WALKED).
// A test that reads only a crate's or the spec's files by path runs beside those, never on its own: it would take the
// module's whole build to read a file, and `--changed` never ran it.
// A change to a language's words (LANGUAGE_WORDS) selects the tests that can read a language: `i18n.ts` loads them only
// when a test switches the language, so an English test's graph reaches them and its result cannot depend on them. By the
// graph, every screen that calls `t()` ran, past the gate's time, and a gate that runs out of time has said nothing (#10756).
//
// The module costs more than most changes' tests (4 to 6 minutes when a crate changed), so it is built only for
// tests to load. With none selected, a crate's change is compiled for the module's target unoptimized instead, which
// fails on all the release build would (clippy and the tests compile the crates for this machine alone), and the
// module is still built when what builds it changed (BUILDS_MODULE).
//
// The audio and fx layers and the art convention test are left to CI and the daily run, as they always were (LEFT_OUT).
// The last lines it prints say what the module and the tests took.

import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const TESTS = "apps/web/src";
const GLUE = join(ROOT, "apps/web/src/wasm/pkg/jackioh_wasm.js");
/** Each language's two files: its sentences, and its card words (`src/i18n/languages.ts`). */
export const LANGUAGE_WORDS = /^(apps\/web\/src\/i18n|crates\/cards\/languages)\/[\w-]+\.json$/;

/** ci.yml's `web (left out)` runs these when their folder changes, and super.yml's `web-extra` daily. */
export const LEFT_OUT = ["**/src/audio/**", "**/src/fx/**", "**/src/cards/art/convention.test.ts"];
const LEFT_OUT_PATH = /^apps\/web\/src\/(audio\/|fx\/|cards\/art\/convention\.test\.ts$)/;
/** They walk the tree too, and take minutes; ci.yml's `web (left out)` runs them for what they read (`web_promote`). */
const PROMOTE = /\/promote-(production|staging)\.test\.ts$/;

/** A test that walks the sources, by what it calls (`test/sourceFiles.ts` is the shared walk). */
const WALKS = /readdirSync\(|import\.meta\.glob\(|sourceFiles/;
/** What those walk. */
const WALKED = /^(apps|e2e|scripts|\.github)\//;
/** A test that can load a language's words says so: what switches or loads one, where the choice is kept, or Chinese. */
const READS_LANGUAGE = /zh|setLocale|LOCALE|language-|loadLanguage|LanguageButton|[\u4e00-\u9fff]/i;

/** What decides how the module is built or bound, so compiling the crates alone would miss what breaks it. */
const BUILDS_MODULE =
  /^(Cargo\.(toml|lock)|rust-toolchain\.toml|\.cargo\/.*|scripts\/build-wasm\.sh|bot\/web-gate\.mjs|crates\/wasm\/.*|crates\/[^/]+\/(Cargo\.toml|build\.rs))$/;

/** `build` for tests to load or when what builds it changed, `compile` for any other crate change, else `none`. */
export function moduleStep(changed, tests) {
  if (tests > 0 || changed.some((file) => BUILDS_MODULE.test(file))) return "build";
  return changed.some((file) => file.startsWith("crates/")) ? "compile" : "none";
}

/**
 * The tests no module graph selects for `changed`: `tests` maps each test file to its text, `helpers` each file
 * under a `test/` folder that is no test to its own.
 */
export function readersOf(changed, tests, helpers) {
  const walked = changed.some((file) => WALKED.test(file));
  const language = changed.some((file) => LANGUAGE_WORDS.test(file));
  const languageHelpers = [...helpers].filter(([, text]) => READS_LANGUAGE.test(text)).map(([file]) => quoted(basename(file)));
  const names = changed.map((file) => quoted(basename(file)));
  const picks = ([file, text]) => {
    const says = (patterns) => patterns.some((pattern) => pattern.test(text));
    return (
      says(names) ||
      (walked && WALKS.test(text) && !PROMOTE.test(file)) ||
      (language && (READS_LANGUAGE.test(text) || says(languageHelpers)))
    );
  };
  return [...tests].filter(picks).map(([file]) => file);
}

/** A string or a path in the code that ends in `name`, so a comment that cites a file picks nothing. */
function quoted(name) {
  return new RegExp(`["'\`/]${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}["'\`]`);
}

function git(...args) {
  return execFileSync("git", args, { cwd: ROOT, encoding: "utf8", maxBuffer: 1 << 28 })
    .split("\n")
    .filter((line) => line !== "");
}

/** What the change holds, as `vitest --changed` reads it: the branch's commits, and what is not committed yet. */
function changedSince(base) {
  return [
    ...new Set([
      ...git("diff", "--no-renames", "--name-only", `${base}...HEAD`),
      ...git("diff", "--no-renames", "--name-only", "HEAD"),
      ...git("ls-files", "--others", "--exclude-standard"),
    ]),
  ];
}

function sources() {
  const tests = new Map();
  const helpers = new Map();
  for (const entry of readdirSync(join(ROOT, TESTS), { recursive: true, encoding: "utf8" })) {
    const file = `${TESTS}/${entry.split(sep).join("/")}`;
    if (!/\.tsx?$/.test(file) || LEFT_OUT_PATH.test(file)) continue;
    const isTest = /\.test\.tsx?$/.test(file);
    if (!isTest && !file.includes("/test/")) continue;
    (isTest ? tests : helpers).set(file, readFileSync(join(ROOT, file), "utf8"));
  }
  return { tests, helpers };
}

/** Vitest's own `--changed` answer for `files`, through its API: `vitest list` cannot be given the files. */
async function graphTests(files) {
  if (files.length === 0) return [];
  // Vitest runs every test when a module fails to load, and the module's glue, gitignored, may not be built yet.
  const stub = !existsSync(GLUE);
  if (stub) {
    mkdirSync(dirname(GLUE), { recursive: true });
    writeFileSync(GLUE, "export const initSync = () => {};\nexport default initSync;\n");
  }
  const { createVitest } = await import("vitest/node");
  const vitest = await createVitest("test", { root: ROOT, project: ["web"], watch: false });
  try {
    vitest.config.related = files.map((file) => resolve(ROOT, file));
    const specs = await vitest.getRelevantTestSpecifications();
    return specs.map((spec) => relative(ROOT, spec.moduleId).split(sep).join("/"));
  } finally {
    await vitest.close();
    if (stub) rmSync(GLUE);
  }
}

/** The tests a change to `changed` can affect, sorted. */
export async function selectTests(changed) {
  const { tests, helpers } = sources();
  const graph = await graphTests(changed.filter((file) => !LANGUAGE_WORDS.test(file)));
  const own = [...graph, ...readersOf(changed.filter((file) => WALKED.test(file) || LANGUAGE_WORDS.test(file)), tests, helpers)];
  const picked = new Set(own.length === 0 ? [] : [...own, ...readersOf(changed, tests, helpers)]);
  return [...picked].filter((file) => !LEFT_OUT_PATH.test(file)).sort();
}

function run(command, args) {
  const started = Date.now();
  const { status, error } = spawnSync(command, args, { cwd: ROOT, stdio: "inherit" });
  if (error) throw error;
  return { code: status ?? 1, seconds: Math.round((Date.now() - started) / 1000) };
}

async function gate(base) {
  const changed = changedSince(base);
  const tests = await selectTests(changed);
  const step = moduleStep(changed, tests.length);
  const said = [`web-gate: ${tests.length} test files for ${changed.length} changed files`];
  let code = 0;
  if (step !== "none") {
    const made =
      step === "build"
        ? run("sh", ["scripts/build-wasm.sh"])
        : run("cargo", ["build", "-p", "jackioh-wasm", "--target", "wasm32-unknown-unknown", "--features", "preview", "--config", "profile.dev.debug=0"]);
    code = made.code;
    said.push(`web-gate: the module (${step}) took ${made.seconds} s`);
  }
  if (code === 0 && tests.length > 0) {
    const ran = run("pnpm", ["exec", "vitest", "run", "--project", "web", ...LEFT_OUT.flatMap((glob) => ["--exclude", glob]), ...tests]);
    code = ran.code;
    said.push(`web-gate: the tests took ${ran.seconds} s`);
  }
  // On stderr, which the gate runner puts last, so the split survives its cut of a long output.
  console.error(said.join("\n"));
  return code;
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [first, ...files] = process.argv.slice(2);
  if (first === undefined) {
    console.error("usage: node bot/web-gate.mjs <base> | --list <file>…");
    process.exit(2);
  }
  if (first === "--list") {
    console.log((await selectTests(files)).join("\n"));
    process.exit(0);
  }
  process.exit(await gate(first));
}
