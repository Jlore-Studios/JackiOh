// scripts/ci-scope.sh: a line may be false only when nothing its job reads changed; every doubt
// comes out all true. The scans at the end hold `web` and `e2e` to every path their sources name
// (#5002); acceptance.rs holds the Rust groups to `cargo metadata`.

import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, posix } from "node:path";
import { fileURLToPath } from "node:url";

import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { stripTrailingSlashes } from "./navigate.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const SCRIPT = join(ROOT, "scripts/ci-scope.sh");

const NAMES = [
  "full",
  "db",
  "db_sql",
  "db_store",
  "db_deploy",
  "clippy",
  "rust_engine_rules",
  "rust_engine",
  "rust_cards_lib",
  "rust_cards",
  "rust_server",
  "rust_ai",
  "rust_ai_slow",
  "rust_tools_wasm",
  "rust_sims",
  "jackioh_build",
  "jackioh_checks",
  "daily_tests",
  "daily_tests_ai",
  "daily_tests_tools",
  "daily_tests_others",
  "pool_probe",
  "fuzz_full",
  "web",
  "web_promote",
  "web_audio",
  "web_fx",
  "e2e",
  "e2e_new",
] as const;
type Name = (typeof NAMES)[number];
type Answer = Record<Name, boolean>;

/** ci.yml's `rust-test` groups' lines (.github/ci/rust-test.toml). */
const RUST = [
  "rust_engine_rules",
  "rust_engine",
  "rust_cards_lib",
  "rust_cards",
  "rust_server",
  "rust_ai",
  "rust_ai_slow",
  "rust_tools_wasm",
  "rust_sims",
] as const satisfies readonly Name[];

/** The release build of `jackioh` and the checks on it (#6039): on whenever `full` is, whatever changed, so `onFor` leaves them out and their own case holds them. */
const ALWAYS = ["jackioh_build", "jackioh_checks"] as const satisfies readonly Name[];

/** The daily tests' parts (#6182): `rust (daily tests, <part>)`, one job each, by the folders of .github/ci/daily_tests.py's PARTS. */
const DAILY_PARTS = ["daily_tests_ai", "daily_tests_tools", "daily_tests_others"] as const satisfies readonly Name[];

/** A pull request's daily-size checks (#6013, #6014): each has its own cases below, where the files' contents and whether the diff adds them decide, which `change`'s one-line new files cannot say; `onFor` leaves them out. */
const DAILY_SIZE = ["daily_tests", "fuzz_full", "e2e_new", ...DAILY_PARTS] as const satisfies readonly Name[];

/** A change every line but the db suites runs for. */
const ENGINE = "crates/engine/src/reduce.rs";

/** Bot and watcher workflows; env-production.test.ts reads every workflow, so each runs `web` (#5002). */
const READ_WORKFLOWS = [
  ".github/workflows/bot-commands.yml",
  ".github/workflows/bot-night.yml",
  ".github/workflows/squishy-run.yml",
  ".github/workflows/squishy-commands.yml",
  ".github/workflows/triage.yml",
  ".github/workflows/ci-duration.yml",
  ".github/workflows/pr-title.yml",
];

let repo = "";
let baseSha = "";

/** Background upkeep off (#1016): git 2.54's detached repack can remove an objects/xx dir a `git add` just made. */
const GIT_CONFIG = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "maintenance.auto=false", "-c", "gc.auto=0"];

function git(...args: string[]): string {
  return execFileSync("git", [...GIT_CONFIG, ...args], { cwd: repo, encoding: "utf8" }).trim();
}

function changeFiles(contents: Record<string, string>, parent = "base"): { base: string; head: string } {
  // Own index over the first commit's tree: one process, no checkout.
  const files = mkdtempSync(join(tmpdir(), "ci-scope-change-"));
  for (const [file, content] of Object.entries(contents)) {
    mkdirSync(dirname(join(files, file)), { recursive: true });
    writeFileSync(join(files, file), content);
  }
  const head = execFileSync(
    "sh",
    [
      "-c",
      'dir=$1; parent=$2; shift 2; git read-tree "$parent" && (cd "$dir" && git add --ignore-removal .) && git "$@" commit-tree "$(git write-tree)" -p "$parent" -m change',
      "sh",
      files,
      parent,
    ].concat(GIT_CONFIG),
    {
      cwd: repo,
      encoding: "utf8",
      env: { ...process.env, GIT_DIR: join(repo, ".git"), GIT_INDEX_FILE: join(repo, ".git", "change-index") },
    },
  ).trim();
  rmSync(files, { recursive: true, force: true });
  return { base: parent === "base" ? baseSha : parent, head };
}

/** The lines for a pull request that changes files main already holds: `before` on main, then `after` over it. */
function editFor(before: Record<string, string>, after: Record<string, string>): Answer {
  const { base, head } = changeFiles(after, changeFiles(before).head);
  return lines(base, head);
}

const change = (...files: string[]): { base: string; head: string } =>
  changeFiles(Object.fromEntries(files.map((file) => [file, `${file}\n`])));

function lines(base: string | undefined, head: string | undefined): Answer {
  const args = [SCRIPT, ...(base === undefined ? [] : [base]), ...(head === undefined ? [] : [head])];
  const run = spawnSync("sh", args, { cwd: repo, encoding: "utf8" });
  expect(run.status, run.stderr).toBe(0);
  const out = run.stdout.trim().split("\n");
  for (const line of out) expect(line, run.stdout).toMatch(/^[a-z0-9_]+=(true|false)$/);
  expect(out.map((line) => line.split("=")[0]), run.stdout).toEqual([...NAMES]);
  return Object.fromEntries(out.map((line) => [line.split("=")[0], line.endsWith("=true")])) as Answer;
}

const every = (value: boolean): Answer => Object.fromEntries(NAMES.map((name) => [name, value])) as Answer;

function answerFor(...files: string[]): Answer {
  const { base, head } = change(...files);
  return lines(base, head);
}

const onFor = (...files: string[]): Name[] => {
  const answer = answerFor(...files);
  const elsewhere: readonly Name[] = [...ALWAYS, ...DAILY_SIZE];
  return NAMES.filter((name) => answer[name] && !elsewhere.includes(name));
};

/** The lines for a pull request that adds `contents`, each file with its text. */
function changeFilesAnswer(contents: Record<string, string>): Answer {
  const { base, head } = changeFiles(contents);
  return lines(base, head);
}

const fullFor = (...files: string[]): boolean => answerFor(...files).full;
const dbFor = (...files: string[]): boolean => answerFor(...files).db;
const fullAndDb = (answer: Answer): { full: boolean; db: boolean } => ({ full: answer.full, db: answer.db });

beforeAll(() => {
  repo = mkdtempSync(join(tmpdir(), "ci-scope-"));
  git("init", "-q", "-b", "main");
  writeFileSync(join(repo, "README.md"), "start\n");
  git("add", "-A");
  git("commit", "-q", "-m", "start");
  git("tag", "base");
  baseSha = git("rev-parse", "base");
});

afterAll(() => {
  rmSync(repo, { recursive: true, force: true });
});

describe("scripts/ci-scope.sh", () => {
  it("skips the heavy jobs for a diff of the night bot's own files and nothing else", () => {
    expect(onFor("bot/harness/state.py")).toEqual([]);
    expect(onFor("bot/archive/aws-machine/README.md", ".harness/config.json")).toEqual([]);
    expect(onFor("bot/tests/test_cross.py")).toEqual([]);
    expect(onFor("bot/web-gate.mjs"), "web-gate.test.ts runs it (#8277)").toEqual(["full", "web"]);
    expect(onFor("CLAUDE.md", "AGENTS.md", "GEMINI.md", "bot/README.md")).toEqual([]);
    // The repository's meta, which only GitHub reads (the workflows are not among it, #5002).
    expect(
      onFor(
        "CONTRIBUTING.md",
        ".github/ISSUE_TEMPLATE/patch.yml",
        ".github/ISSUE_TEMPLATE/config.yml",
        ".github/pull_request_template.md",
        ".github/CODEOWNERS",
      ),
    ).toEqual([]);
    // Squishy (#60): its switches.
    expect(onFor(".squishy/config.json")).toEqual([]);
    // The training docs: no job reads them.
    expect(onFor("training/README.md", "training/improve.md", "training/gather.md")).toEqual([]);
    // The notebooks' project (#445): only super.yml reads it.
    expect(onFor("analysis/notebooks/01-card-win-rates.ipynb", "analysis/jackioh_records/load.py", "analysis/uv.lock")).toEqual([]);
  });

  // One case per file, as below: each is two script runs.
  it.each(READ_WORKFLOWS)("#5002 runs web, and nothing else, for %s, which env-production.test.ts reads", (file) => {
    expect(onFor(file), file).toEqual(["full", "web"]);
    expect(onFor("bot/harness/state.py", file), `bot + ${file}`).toEqual(["full", "web"]);
  });

  it("#5002 runs web alone for all seven together, and narrows nothing else", () => {
    expect(onFor(...READ_WORKFLOWS)).toEqual(["full", "web"]);
    expect(answerFor(".github/workflows/ci.yml", ...READ_WORKFLOWS)).toEqual(answerFor(".github/workflows/ci.yml"));
    expect(answerFor(ENGINE, ...READ_WORKFLOWS)).toEqual(answerFor(ENGINE));
  });

  it("skips the heavy jobs for a diff of only the mutation-testing config", () => {
    expect(onFor(".cargo/mutants.toml")).toEqual([]);
    expect(onFor("bot/harness/state.py", ".cargo/mutants.toml")).toEqual([]);
  });

  it("#7244 runs the tools group, and only it, for a mutant script, which the shellcheck tests read", () => {
    for (const file of ["scripts/mutants.sh", "scripts/mutants-runner.sh"]) {
      expect(onFor(file), file).toEqual(["full", "rust_tools_wasm"]);
      expect(onFor("bot/harness/state.py", file), `bot + ${file}`).toEqual(["full", "rust_tools_wasm"]);
    }
  });

  it("#6033 skips the heavy jobs for a diff of only CI's time budget script, which bot selftest tests", () => {
    expect(onFor(".github/ci/duration.py")).toEqual([]);
    expect(onFor(".github/ci/duration.py", ".github/workflows/ci-duration.yml")).toEqual(["full", "web"]);
    expect(answerFor(".github/ci/duration.py", ".github/ci/matrix.py")).toEqual(answerFor(".github/ci/matrix.py"));
  });

  it("scopes a shared-crate change beside .cargo/mutants.toml as the shared crate alone", () => {
    expect(answerFor(".cargo/mutants.toml")).toEqual(every(false));
    expect(answerFor("crates/shared/src/lib.rs", ".cargo/mutants.toml")).toEqual(answerFor("crates/shared/src/lib.rs"));
  });

  it("scopes a run-crate change beside scripts/mutants.sh as the run crate alone", () => {
    expect(onFor("scripts/mutants.sh")).toEqual(["full", "rust_tools_wasm"]);
    expect(answerFor("crates/run/src/lib.rs", "scripts/mutants.sh")).toEqual(answerFor("crates/run/src/lib.rs"));
  });

  // One case per file, to stay under vitest's time limit.
  it.each([
    "crates/engine/src/reduce.rs",
    "crates/cards/catalog.json",
    "crates/ai/src/decide.rs",
    "crates/ai/generation.json",
    "crates/server/src/main.rs",
    "crates/tools/src/fuzz.rs",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "scripts/build-wasm.sh",
    "apps/web/src/main.tsx",
    "e2e/cypress/e2e/01-hotseat-full-game.cy.ts",
    // `spec check` reads the notes; training/history/ is no skip-list path.
    "spec/rulings/R0195.md",
    "spec/README.md",
    "training/history/improve.jsonl",
    // The tools' test of shadow_ban.rs reads the sweep reports of record.
    "training/history/sweep-2026-10-12.md",
    // R1994000: the tools' test holds `stats report --games` to the notebooks' fixtures.
    "analysis/fixtures/games.report.json",
    // R5289000: the tools' `format-json --check` holds it to the record-per-line layout.
    "analysis/fixtures/dev-40.report.json",
    "training/loop.sh.bak",
    "training/lanes/x.ts",
    "SPEC.md",
    "BUILD.md",
    "REVIEW.md",
    "README.md",
    "docs/architecture.md",
    "docs/radiant-audit.md",
    "package.json",
    "pnpm-lock.yaml",
    "wrangler.jsonc",
    "apps/edge/src/index.ts",
    "scripts/ci-scope.sh",
    ".github/workflows/ci.yml",
    ".github/workflows/super.yml",
    ".github/coverage-floor.txt",
    ".github/mutants-floor.txt",
    // promote-production.test.ts runs the script and reads the workflow; promote-staging.test.ts too.
    ".github/workflows/promote-production.yml",
    "scripts/promote-production.sh",
    ".github/workflows/promote-staging.yml",
    "scripts/promote-staging.sh",
    // Staging's deploy and the live check it shares.
    ".github/workflows/deploy-staging.yml",
    ".github/actions/poll-live/action.yml",
    ".github/actions/setup/action.yml",
    ".github/workflows/bot-selftest.yml-not",
    "apps/bot/x.ts",
    "botany/x.ts",
    ".harness-copy/x.json",
    ".squishy-copy/x.json",
    ".github/workflows/squishy-run.yml-not",
    ".github/ISSUE_TEMPLATE-copy/x.yml",
    ".github/CODEOWNERS.bak",
    "docs/CONTRIBUTING.md",
    "analysis-copy/x.py",
    "crates/tools/analysis/x.rs",
    "infra/github.json",
  ])("runs everything the moment %s changes, alone or beside the bot's code", (file) => {
    expect(fullFor(file), file).toBe(true);
    expect(fullFor("bot/harness/state.py", file), `bot + ${file}`).toBe(true);
  });

  it("runs everything when it cannot tell what changed", () => {
    const { base, head } = change("bot/harness/state.py");
    expect(lines(base, head)).toEqual(every(false));
    expect(lines(undefined, undefined)).toEqual(every(true));
    expect(lines(base, undefined)).toEqual(every(true));
    expect(lines(base, base)).toEqual(every(true));
    expect(lines("0".repeat(40), head)).toEqual(every(true));
    expect(lines(base, "not-a-commit")).toEqual(every(true));
  });

  // One case per file: one case for all ran past vitest's 5 s (#3418).
  it.each([
    "crates/server/migrations/0027_new.sql",
    "crates/server/src/db/pg.rs",
    "crates/server/src/db/migrate.rs",
    "crates/server/Dockerfile",
    "wrangler.jsonc",
    "crates/server/.env.example",
    "crates/server/tests/sql/01_schema_invariants.sql",
    "crates/server/tests/db/run.sh",
    "crates/server/tests/deploy/rehearse.sh",
    "crates/server/tests/store/contract.rs",
    "crates/server/Cargo.toml",
    // The store writes the shared crate's series rows and frozen decks (#3098).
    "crates/shared/src/series.rs",
    "crates/shared/Cargo.toml",
    "Cargo.lock",
  ])("runs the db job for %s, which it tests against Postgres, alone or beside the engine or the bot's code", (file) => {
    expect(fullAndDb(answerFor(file)), file).toEqual({ full: true, db: true });
    expect(dbFor(ENGINE, file), `engine + ${file}`).toBe(true);
    expect(dbFor("bot/harness/state.py", file), `bot + ${file}`).toBe(true);
  });

  it.each([
    "crates/engine/src/reduce.rs",
    "crates/server/src/api/queue.rs",
    "crates/server/src/actor/match_actor.rs",
    "crates/server/tests/api/queue.rs",
    "crates/server/tests/server.rs",
    "crates/server/tests/support/deps.rs",
    "crates/server/tests/support/engine.rs",
    "crates/shared/tests/series.rs",
    "crates/server/src/dbx.rs",
    "crates/server/Dockerfile.dev",
    "crates/server-db/x.rs",
    "Cargo.toml",
    "apps/web/src/main.tsx",
    "docs/architecture.md",
  ])("leaves the db job off for %s, which it does not test against Postgres", (file) => {
    expect(fullAndDb(answerFor(file)), file).toEqual({ full: true, db: false });
  });

  it("leaves the db job and the heavy jobs off for the bot's code alone", () => {
    expect(fullAndDb(answerFor("bot/harness/state.py", ".harness/config.json"))).toEqual({ full: false, db: false });
  });

  it("counts a moved file's old path as well as its new one", () => {
    git("checkout", "-q", "-B", "work", "base");
    mkdirSync(join(repo, "crates/server/migrations"), { recursive: true });
    writeFileSync(join(repo, "crates/server/migrations/0001_init.sql"), "create table t (id int);\n".repeat(20));
    git("add", "-A");
    git("commit", "-q", "-m", "migration");
    const before = git("rev-parse", "HEAD");
    mkdirSync(join(repo, "bot"), { recursive: true });
    git("mv", "crates/server/migrations/0001_init.sql", "bot/0001_init.sql");
    git("commit", "-q", "-m", "moved into the bot's directory");
    expect(fullAndDb(lines(before, git("rev-parse", "HEAD")))).toEqual({ full: true, db: true });
  });

  it("reads what the branch changed, not what main changed since it was cut", () => {
    git("checkout", "-q", "-B", "work", "base");
    mkdirSync(join(repo, "bot"), { recursive: true });
    writeFileSync(join(repo, "bot/a.py"), "x\n");
    git("add", "bot/a.py");
    git("commit", "-q", "-m", "branch");
    const branch = git("rev-parse", "HEAD");
    git("checkout", "-q", "-B", "later-main", "base");
    mkdirSync(join(repo, "crates/server/migrations"), { recursive: true });
    writeFileSync(join(repo, "crates/server/migrations/0099_new.sql"), "x\n");
    git("add", "crates/server/migrations/0099_new.sql");
    git("commit", "-q", "-m", "main moved");
    const moved = git("rev-parse", "HEAD");
    expect(lines(moved, branch).full).toBe(false);
    expect(lines(moved, branch).db).toBe(false);
  });

  it("runs every job but the db suites for the workspace's manifests, toolchain, cargo settings, workflows and this script", () => {
    for (const file of ["Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml", ".github/workflows/ci.yml", ".github/actions/setup/action.yml", "scripts/ci-scope.sh"]) {
      expect(onFor(file), file).toEqual(["full", "clippy", ...RUST, "web", "web_promote", "web_audio", "web_fx", "e2e"]);
    }
    // The lockfile also picks the store's sqlx, so it runs two db suites.
    expect(onFor("Cargo.lock")).toEqual(["full", "db", "db_store", "db_deploy", "clippy", ...RUST, "web", "web_promote", "web_audio", "web_fx", "e2e"]);
  });

  // [db_sql, db_store, db_deploy], one path for each pattern the script's db block names.
  const DB: [string, [boolean, boolean, boolean]][] = [
    ["crates/server/migrations/0034_new.sql", [true, true, true]],
    ["crates/server/tests/sql/01_schema_invariants.sql", [true, false, false]],
    ["crates/server/tests/sql/run.sh", [true, false, false]],
    ["crates/server/tests/db/bootstrap.sql", [false, true, true]],
    ["crates/server/src/db/pg.rs", [false, true, true]],
    ["crates/server/src/db/migrate.rs", [false, true, true]],
    ["crates/server/Cargo.toml", [false, true, true]],
    ["Cargo.lock", [false, true, true]],
    ["crates/server/tests/db/run.sh", [false, true, false]],
    ["crates/server/tests/db/grants.sql", [false, true, false]],
    ["crates/server/tests/store/contract.rs", [false, true, false]],
    ["crates/server/tests/support/test_app.rs", [false, true, false]],
    ["crates/server/tests/server_store.rs", [false, true, false]],
    // The seed test counts the shipped sets' tags (#2204).
    ["crates/cards/catalog.json", [false, true, false]],
    ["crates/engine/src/wire/catalog_types.rs", [false, true, false]],
    // The store's SQL outside src/db/ (#8554).
    ["crates/server/src/bot_api/store.rs", [false, true, false]],
    ["crates/server/src/bot_api/arena_store.rs", [false, true, false]],
    ["crates/server/src/admin/daily.rs", [false, true, false]],
    ["crates/server/src/runs.rs", [false, true, false]],
    ["crates/server/src/cli/seed_accounts.rs", [false, true, false]],
    ["crates/server/src/env.rs", [false, false, true]],
    ["crates/server/src/main.rs", [false, false, true]],
    ["crates/server/src/app.rs", [false, false, true]],
    // The catalog's seeding, which tests/store/seed_catalog.rs runs on Postgres (#8554).
    ["crates/server/src/cli/seed_catalog.rs", [false, true, true]],
    ["crates/server/src/api/catalog.rs", [false, false, true]],
    ["crates/server/Dockerfile", [false, false, true]],
    // The rehearsal builds and runs the image as wrangler.jsonc says.
    ["wrangler.jsonc", [false, false, true]],
    ["crates/server/.env.example", [false, false, true]],
    ["crates/server/tests/deploy/rehearse.sh", [false, false, true]],
    // Every db job pulls postgres through it (#6611).
    ["scripts/pull-image.sh", [true, true, true]],
  ];
  for (const [file, [sql, store, deploy]] of DB) {
    it(`runs each db suite only on what that suite tests: ${file}`, () => {
      for (const files of [[file], [ENGINE, file], ["bot/harness/state.py", file]]) {
        const { db, db_sql, db_store, db_deploy } = answerFor(...files);
        expect({ db, db_sql, db_store, db_deploy }, files.join(" + ")).toEqual({ db: true, db_sql: sql, db_store: store, db_deploy: deploy });
      }
    });
  }

  const SCOPED: Record<"clippy" | "web" | "e2e", { on: string[]; off: string[] }> = {
    clippy: {
      on: [
        "crates/server/src/main.rs",
        "crates/cards/build.rs",
        "crates/engine/Cargo.toml",
        "crates/engine/clippy.toml",
        "rustfmt.toml",
        ".cargo/config.toml",
      ],
      off: ["apps/web/src/main.tsx", "crates/cards/catalog.json", "crates/server/migrations/0034_new.sql", "docs/architecture.md"],
    },
    web: {
      on: [
        "apps/web/src/main.tsx",
        "e2e/support/commands.ts",
        "crates/cards/catalog.json",
        "crates/ai/src/decide.rs",
        "crates/wasm/src/lib.rs",
        "crates/shared/src/series.rs",
        // i18n.test.ts reads the engine's Call to Chaos and modifier labels (R711000).
        "crates/engine/src/view_for.rs",
        "crates/engine/src/subsystems/call_to_chaos_stinky.rs",
        "crates/server/Cargo.toml",
        "crates/tools/Cargo.toml",
        "crates/server/src/env.rs",
        // apps/edge's config test holds the probe routes the Worker calls.
        "crates/server/src/app.rs",
        // R6165000.
        "crates/server/src/api/stats.rs",
        "crates/server/Dockerfile",
        "crates/server/tests/deploy/rehearse.sh",
        "crates/engine/tests/fixtures/code-input-cases.json",
        "crates/server/tests/fixtures/practice-claim.json",
        // The shared crate's quest pool: the quests panel's test holds its titles to zh-CN (#3104).
        "crates/shared/quests.json",
        "spec/05-card-types.md",
        "package.json",
        "wrangler.jsonc",
        // The Worker in front of the server: the web job lints, typechecks and tests it.
        "apps/edge/src/index.ts",
        "apps/edge/src/routing.test.ts",
        "apps/edge/package.json",
        "apps/edge/tsconfig.json",
        // The web job's eslint reads the hooks violations it holds (#4978).
        "eslint-suppressions.json",
      ],
      off: [
        "crates/server/src/api/queue.rs",
        "crates/tools/src/fuzz.rs",
        "crates/engine/tests/rules/after_attack.rs",
        "crates/cards/tests/cross/catalog.rs",
        "crates/ai/tests/ai/shadow_ban.rs",
        "crates/wasm/tests/x.rs",
        "crates/shared/tests/series.rs",
        "crates/server/README.md",
        "crates/engine/README.md",
        "docs/architecture.md",
        "training/history/improve.jsonl",
        "reviews/x.md",
        "analysis/README.md",
        "infra/github.json",
        "SPEC.md",
        "BUILD.md",
        "REVIEW.md",
        "README.md",
        "ARCHITECTURE-CCG.md",
        "JackiOh_Core_Cards.md",
      ],
    },
    e2e: {
      on: [
        "apps/web/src/main.tsx",
        "crates/server/src/main.rs",
        "crates/server/migrations/0034_new.sql",
        "crates/tools/src/replay.rs",
        // e2e's replay and catalog-version run these (#4219); every cargo command loads a manifest.
        "crates/tools/src/main.rs",
        "crates/tools/src/catalog.rs",
        "crates/tools/src/patches.rs",
        "crates/tools/Cargo.toml",
        "crates/cards/catalog.json",
        "crates/engine/tests/golden/01-hotseat-full-game.json",
        "package.json",
        "scripts/build-wasm.sh",
      ],
      off: [
        "crates/server/tests/api/queue.rs",
        "crates/engine/tests/rules/after_attack.rs",
        "crates/cards/README.md",
        // No command e2e runs reads these (#4219).
        "crates/tools/src/fuzz.rs",
        "crates/tools/src/classify.rs",
        "crates/tools/fuzz-corpus/seed-8-v0.4.12d.json",
        "crates/tools/perf-corpus/plain-1-v0.6.14c.json",
        "apps/web/src/net/ci-scope.test.ts",
        "apps/web/src/game/Board.test.tsx",
        "docs/architecture.md",
        "spec/rulings/R0195.md",
        "training/history/improve.jsonl",
        "reviews/x.md",
        "analysis/README.md",
        "infra/github.json",
        "SPEC.md",
        "JackiOh_Core_Cards.md",
        "crates/server/Dockerfile",
        "wrangler.jsonc",
        // e2e smoke boots jackioh-server behind no Worker.
        "apps/edge/src/index.ts",
        "apps/edge/src/routing.test.ts",
        "eslint.config.js",
        "eslint-suppressions.json",
        "vitest.config.ts",
        "scripts/browse.sh",
        "scripts/patches-ship.sh",
        "scripts/promote-production.sh",
        "scripts/promote-staging.sh",
        "scripts/server-image.sh",
        "scripts/deploy-rollback.sh",
        "scripts/worktree.sh",
      ],
    },
  };
  for (const [line, { on, off }] of Object.entries(SCOPED) as [keyof typeof SCOPED, (typeof SCOPED)[keyof typeof SCOPED]][]) {
    it.each(on)(`runs ${line} for %s, which its job reads`, (file) => {
      expect(answerFor(file)[line], file).toBe(true);
    });
    it.each(off)(`leaves ${line} off for %s, which its job does not read, unless something else turns it on`, (file) => {
      expect(answerFor(file)[line], file).toBe(false);
      expect(answerFor(ENGINE, file)[line], `engine + ${file}`).toBe(true);
    });
  }

  // #4219: the fuzz plus a file that turns e2e on still turns it on.
  it.each([
    "crates/tools/src/replay.rs",
    "crates/tools/src/main.rs",
    "crates/tools/src/catalog.rs",
    "crates/tools/src/patches.rs",
    "crates/tools/Cargo.toml",
    "apps/web/src/main.tsx",
  ])("#4219 keeps e2e on for a diff of crates/tools/src/fuzz.rs and %s", (file) => {
    expect(answerFor("crates/tools/src/fuzz.rs", file).e2e, file).toBe(true);
  });

  it("#4219 changes only the e2e line for the tools' sources", () => {
    expect(onFor("crates/tools/src/fuzz.rs")).toEqual(["full", "clippy", "rust_tools_wasm", "rust_sims"]);
    expect(onFor("crates/tools/fuzz-corpus/seed-8-v0.4.12d.json")).toEqual(["full", "rust_tools_wasm", "rust_sims"]);
    expect(onFor("crates/tools/perf-corpus/plain-1-v0.6.14c.json")).toEqual(["full", "rust_tools_wasm", "rust_sims"]);
    expect(onFor("crates/tools/src/replay.rs")).toEqual(["full", "clippy", "rust_tools_wasm", "rust_sims", "e2e"]);
    expect(onFor("crates/tools/Cargo.toml")).toEqual(["full", "clippy", "rust_tools_wasm", "rust_sims", "web", "e2e"]);
  });

  it("#6298 runs the tools' shellcheck lint for a shell script, and keeps the script's other lines", () => {
    expect(onFor("scripts/worktree.sh")).toEqual(["full", "rust_tools_wasm", "web"]);
    expect(onFor("crates/server/tests/sql/run.sh")).toEqual(["full", "db", "db_sql", "rust_server", "rust_tools_wasm"]);
    expect(onFor("bot/selftest.sh")).not.toContain("rust_tools_wasm");
  });

  it("runs the merge queue's fuzz slice, and only it, for its script", () => {
    expect(onFor("scripts/fuzz-slice.sh")).toEqual(["full", "rust_tools_wasm", "rust_sims"]);
    expect(onFor("scripts/ci-shards.toml")).toContain("rust_tools_wasm");
  });

  it("#5723 runs the tools' tests for the comment scanners `comments diff` runs", () => {
    expect(onFor("scripts/comments-go.go")).toEqual(["full", "rust_tools_wasm"]);
    expect(onFor("scripts/comments-ts.mjs")).toContain("rust_tools_wasm");
    expect(onFor("scripts/comments-ts.mjs")).toContain("web");
  });

  it("a legibility fixture runs the tools' tests", () => {
    expect(onFor("e2e/fixtures/legibility/trap-chain.json")).toContain("rust_tools_wasm");
  });

  it("#4371 leaves e2e off for a dashboard-only diff but on for the dashboard's test ids", () => {
    expect(onFor("apps/admin/src/Dashboard.tsx")).toEqual(["full", "web"]);
    expect(onFor("apps/admin/src/testids.ts")).toEqual(["full", "web"]);
    expect(answerFor("apps/admin/src/Dashboard.tsx", "apps/admin/headers.ts").e2e).toBe(false);
    expect(answerFor("apps/admin/src/Dashboard.tsx", "crates/server/src/main.rs").e2e).toBe(true);
    expect(answerFor("apps/admin/src/Dashboard.tsx", "apps/web/src/main.tsx").e2e).toBe(true);
  });

  // `web (left out)`'s promotion tests have their own line.
  const PROMOTE = {
    on: [
      "scripts/promote-production.sh",
      "apps/web/src/net/promote-production.test.ts",
      ".github/workflows/promote-production.yml",
      ".github/workflows/super.yml",
      "scripts/promote-staging.sh",
      "apps/web/src/net/promote-staging.test.ts",
      ".github/workflows/promote-staging.yml",
      "package.json",
      "apps/web/package.json",
      "pnpm-lock.yaml",
      "pnpm-workspace.yaml",
      ".nvmrc",
      "vitest.config.ts",
      "apps/web/vitest.config.ts",
      "apps/web/src/test/setup.ts",
    ],
    off: [
      "apps/web/src/main.tsx",
      "apps/web/src/net/cloudflare-config.test.ts",
      "crates/engine/src/reduce.rs",
      "crates/server/src/main.rs",
      "scripts/build-wasm.sh",
      "apps/edge/src/index.ts",
      "wrangler.jsonc",
      "e2e/support/commands.ts",
      "docs/architecture.md",
    ],
  };
  it.each(PROMOTE.on)("runs promote-production.test.ts, and web, for %s, which it runs, reads or runs on", (file) => {
    const { web, web_promote } = answerFor(file);
    expect({ web, web_promote }, file).toEqual({ web: true, web_promote: true });
  });
  it.each(PROMOTE.off)("leaves promote-production.test.ts off for %s, alone or beside the engine, but not beside its script", (file) => {
    expect(answerFor(file).web_promote, file).toBe(false);
    expect(answerFor(ENGINE, file).web_promote, `engine + ${file}`).toBe(false);
    expect(answerFor("scripts/promote-production.sh", file).web_promote, `script + ${file}`).toBe(true);
  });

  // #6013: the web's tests the shards leave out (the audio layer's, the fx layer's and the art convention
  // test), each per pull request for its own folder and what every web test runs on.
  const LEFT_OUT = {
    web_audio: {
      on: [
        "apps/web/src/audio/soundTables.ts",
        "apps/web/src/audio/voice-manifest.json",
        "apps/web/src/audio/music-manifest.json",
        "apps/web/src/audio/sfx.test.ts",
        "apps/web/public/audio/voice/core-001.ogg",
      ],
      off: ["apps/web/src/fx/director.ts", "apps/web/src/game/Board.tsx", "crates/cards/catalog.json", "apps/web/public/fonts/a.woff2"],
    },
    web_fx: {
      on: ["apps/web/src/fx/director.ts", "apps/web/src/fx/cards/classicplus.test.ts", "apps/web/src/cards/art/manifest.ts", "apps/web/src/cards/art/convention.test.ts"],
      off: ["apps/web/src/audio/sfx.ts", "apps/web/src/cards/CardFace.tsx", "crates/cards/catalog.json", "apps/web/public/audio/voice/core-001.ogg"],
    },
  } as const;
  for (const [line, { on, off }] of Object.entries(LEFT_OUT) as [keyof typeof LEFT_OUT, (typeof LEFT_OUT)[keyof typeof LEFT_OUT]][]) {
    it.each(on)(`#6013 runs ${line}, and web, for %s`, (file) => {
      const answer = answerFor(file);
      expect({ web: answer.web, [line]: answer[line] }, file).toEqual({ web: true, [line]: true });
    });
    it.each(off)(`#6013 leaves ${line} off for %s, alone or beside the engine`, (file) => {
      expect(answerFor(file)[line], file).toBe(false);
      expect(answerFor(ENGINE, file)[line], `engine + ${file}`).toBe(false);
    });
  }
  it("#6013 runs both for what every web test runs on, as web_promote does", () => {
    for (const file of ["pnpm-lock.yaml", "apps/web/vitest.config.ts", "apps/web/src/test/setup.ts"]) {
      const { web_audio, web_fx } = answerFor(file);
      expect({ web_audio, web_fx }, file).toEqual({ web_audio: true, web_fx: true });
    }
  });
  it("#6013 replays #4158 and #5624 (the sound tables, the sfx chunk): each turns web_audio on", () => {
    const P4158 = ["apps/web/README.md", "apps/web/src/audio/soundTables.ts", "apps/web/src/audio/soundTablesLoader.ts", "apps/web/src/routes/chunks.tsx", "e2e/cypress/component/audio-recipes.cy.tsx"];
    const P5624 = ["apps/web/src/audio/sfx.ts", "apps/web/src/audio/types.ts", "apps/web/src/packs/PackOpening.tsx", "e2e/cypress/component/pack-opening.cy.tsx"];
    expect(answerFor(...P4158).web_audio).toBe(true);
    expect(answerFor(...P5624).web_audio).toBe(true);
  });

  // infra/'s records (#8591): bot/go/tests reads infra/github.json and infra/README.md (ci.yml's own
  // `bot` line), and no job reads the email templates, so each runs only the checks on every diff.
  it.each(["infra/github.json", "infra/README.md", "infra/email-templates/recovery.html"])("runs nothing but the checks on every diff for %s", (file) => {
    expect(onFor(file), file).toEqual(["full"]);
  });
  it("#6039 runs the jackioh build and the checks on it whenever anything past the skip list changed", () => {
    for (const file of [ENGINE, "apps/web/src/App.tsx", "docs/architecture.md", "infra/cloudflare.json", ".github/workflows/triage.yml", "scripts/mutants.sh", "scripts/mutants-runner.sh"]) {
      const answer = answerFor(file);
      expect([file, answer.full, ...ALWAYS.map((name) => answer[name])]).toEqual([file, true, true, true]);
    }
    for (const file of ["bot/README.md", ".cargo/mutants.toml"]) {
      const answer = answerFor(file);
      expect([file, answer.full, ...ALWAYS.map((name) => answer[name])]).toEqual([file, false, false, false]);
    }
  });

  const DAILY_TEST = '#[test]\n#[ignore = "daily: a sweep of many games"]\nfn sweeps() {}\n';

  it("#6013 runs a module's daily tests when the diff touches the module they sit in", () => {
    const gate = "crates/tools/src/gate.rs";
    // The module's code changes; its daily test does not.
    expect(editFor({ [gate]: `fn gate() {}\n${DAILY_TEST}` }, { [gate]: `fn gate() -> u8 { 1 }\n${DAILY_TEST}` }).daily_tests).toBe(true);
    // #6014: a pull request that adds a daily test, or changes one, runs it.
    expect(changeFilesAnswer({ "crates/ai/tests/ai/lethal.rs": DAILY_TEST }).daily_tests).toBe(true);
    expect(editFor({ [gate]: DAILY_TEST }, { [gate]: DAILY_TEST.replace("sweeps", "sweeps_more") }).daily_tests).toBe(true);
  });

  it("#6013 leaves the daily tests off for a source that holds none, for the pool probe and outside crates/", () => {
    expect(changeFilesAnswer({ "crates/tools/src/gate.rs": "#[test]\nfn quick() {}\n" }).daily_tests).toBe(false);
    expect(changeFilesAnswer({ "crates/tools/src/gate.rs": '#[test]\n#[ignore = "flaky"]\nfn quick() {}\n' }).daily_tests).toBe(false);
    // A daily test elsewhere in the crate is not the diff's: only a changed file's own count.
    expect(editFor({ "crates/tools/src/gate.rs": DAILY_TEST }, { "crates/tools/src/stats.rs": "fn stats() {}\n" }).daily_tests).toBe(false);
    // The pool probe's daily tests rebuild whole suites: its cards leg runs on pool_probe instead.
    expect(changeFilesAnswer({ "crates/tools/tests/pool_probe.rs": DAILY_TEST }).daily_tests).toBe(false);
    expect(changeFilesAnswer({ "apps/web/src/gate.rs": DAILY_TEST, "crates/tools/README.md": DAILY_TEST }).daily_tests).toBe(false);
    // A source the diff removes holds nothing at the head.
    const { head: held } = changeFiles({ "crates/tools/src/gate.rs": DAILY_TEST });
    const removed = git("commit-tree", git("rev-parse", "base^{tree}"), "-p", held, "-m", "remove");
    expect(lines(held, removed).daily_tests).toBe(false);
  });

  it("#6182 turns on each daily-tests part whose folder holds a changed daily test, and only those", () => {
    const parts = (answer: Answer): Name[] => DAILY_PARTS.filter((name) => answer[name]);
    expect(parts(changeFilesAnswer({ "crates/ai/tests/ai/lethal.rs": DAILY_TEST }))).toEqual(["daily_tests_ai"]);
    expect(parts(changeFilesAnswer({ "crates/tools/src/gate.rs": DAILY_TEST }))).toEqual(["daily_tests_tools"]);
    expect(parts(changeFilesAnswer({ "crates/server/src/sweep.rs": DAILY_TEST }))).toEqual(["daily_tests_others"]);
    const all = changeFilesAnswer({
      "crates/ai/tests/ai/lethal.rs": DAILY_TEST,
      "crates/tools/src/gate.rs": DAILY_TEST,
      "crates/run/src/sweep.rs": DAILY_TEST,
    });
    expect([all.daily_tests, ...parts(all)]).toEqual([true, ...DAILY_PARTS]);
    // A part whose files hold no daily test stays off beside one that does.
    const one = changeFilesAnswer({ "crates/ai/tests/ai/lethal.rs": DAILY_TEST, "crates/tools/src/gate.rs": "fn gate() {}\n" });
    expect(parts(one)).toEqual(["daily_tests_ai"]);
    // Nor a part for the pool probe's.
    expect(parts(changeFilesAnswer({ "crates/tools/tests/pool_probe.rs": DAILY_TEST }))).toEqual([]);
  });

  it("#6114 runs the pool probe's cards leg for a change to the cards or the probe, and nothing else", () => {
    for (const file of [
      "crates/cards/src/scripts/classic/c014_shadowstep.rs",
      "crates/cards/catalog.json",
      "crates/cards/tests/cards.rs",
      "crates/engine/src/testkit/pool_probe.rs",
      "crates/tools/tests/pool_probe.rs",
      "scripts/pool-probe.sh",
      "scripts/ci-shards.toml",
    ]) {
      expect(answerFor(file).pool_probe, file).toBe(true);
    }
    for (const file of ["crates/cards/README.md", "crates/engine/src/combat.rs", "crates/ai/src/lib.rs", "apps/web/src/main.tsx"]) {
      expect(answerFor(file).pool_probe, file).toBe(false);
    }
    expect(onFor("scripts/pool-probe.sh")).toEqual(["full", "rust_tools_wasm", "pool_probe"]);
  });

  it("#6114 runs the pool probe on #5116's diff, whose change to the cards' scripts failed the next day's probe", () => {
    const files = [
      "apps/web/src/cards/rules.test.ts",
      "crates/cards/patches/pending/immutable-stops-stat-buffs-debuffs-keyword-grants-and-auras.json",
      "crates/cards/src/scripts/classic/c014_shadowstep.rs",
      "crates/cards/src/scripts/core/c046_suppressive_aura.rs",
      "crates/engine/src/effects/buff.rs",
      "crates/engine/src/layers.rs",
      "crates/engine/tests/rules/immutable.rs",
      "spec/rulings/R5113000.md",
    ];
    expect(answerFor(...files).pool_probe).toBe(true);
    expect(answerFor(...files.filter((file) => !file.startsWith("crates/cards/"))).pool_probe).toBe(false);
  });

  const FUZZ = "crates/tools/src/fuzz.rs";
  const DUOS = "crates/tools/src/duos_fuzz.rs";
  const fuzzFile = (monitor: string, tests: string): string =>
    `//! The fuzz driver.\nfn monitor() -> u32 { ${monitor} }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn top_up_draws_to_the_hand_size() { assert_eq!(${tests}, ${tests}); }\n}\n`;
  const duosFile = (monitor: string, tests: string): string =>
    `//! The Duos fuzz driver.\nfn monitor() -> u32 { ${monitor} }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn top_up_draws_to_the_hand_size() { assert_eq!(${tests}, ${tests}); }\n}\n`;
  // The real drivers' layout: a test-only helper above the driver code, the boundary at `mod tests`.
  const interleavedFile = (driver: string, tests: string): string =>
    `//! The fuzz driver.\nfn monitor() -> u32 { 1 }\n\n#[cfg(test)]\npub fn decks_for_seed(seed: u32) -> u32 { seed }\n\nfn play_wave() -> u32 { ${driver} }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn top_up_draws_to_the_hand_size() { assert_eq!(${tests}, ${tests}); }\n}\n`;

  it("#6014 runs the daily fuzz for a diff that touches an invariant, a seam or the fuzz monitor", () => {
    expect(answerFor("crates/engine/src/testkit/invariants.rs").fuzz_full).toBe(true);
    expect(answerFor("crates/engine/src/testkit/seams.rs").fuzz_full).toBe(true);
    expect(answerFor("crates/cards/src/scripts/core/c002_speciesist.rs", "crates/engine/src/testkit/invariants.rs").fuzz_full).toBe(true);
    // What `jackioh fuzz` runs: each driver above its test module.
    expect(editFor({ [FUZZ]: fuzzFile("1", "1") }, { [FUZZ]: fuzzFile("2", "1") }).fuzz_full).toBe(true);
    // Lines added above the tests, and a change on both sides.
    expect(editFor({ [FUZZ]: fuzzFile("1", "1") }, { [FUZZ]: `fn added() {}\n${fuzzFile("1", "1")}` }).fuzz_full).toBe(true);
    expect(editFor({ [FUZZ]: fuzzFile("1", "1") }, { [FUZZ]: fuzzFile("2", "2") }).fuzz_full).toBe(true);
    // A file with no test module on a side counts whole.
    expect(changeFilesAnswer({ [FUZZ]: fuzzFile("1", "1") }).fuzz_full).toBe(true);
    expect(editFor({ [FUZZ]: fuzzFile("1", "1") }, { [FUZZ]: "fn monitor() -> u32 { 1 }\n" }).fuzz_full).toBe(true);
  });

  it("#6014 leaves the daily fuzz off for a card script, and for a change to only fuzz.rs's tests (the top-up test)", () => {
    expect(answerFor("crates/cards/src/scripts/core/c002_speciesist.rs").fuzz_full).toBe(false);
    expect(answerFor(ENGINE).fuzz_full).toBe(false);
    expect(answerFor("crates/tools/src/gate.rs", "crates/engine/src/testkit/mod.rs").fuzz_full).toBe(false);
    const edited = editFor({ [FUZZ]: fuzzFile("1", "1") }, { [FUZZ]: fuzzFile("1", "2") });
    expect(edited.fuzz_full).toBe(false);
    // The tools' own tests still run for it.
    expect(edited.rust_tools_wasm).toBe(true);
    // A test appended to the module.
    const longer = fuzzFile("1", "1").replace(/}\n$/, "    #[test]\n    fn another() {}\n}\n");
    expect(editFor({ [FUZZ]: fuzzFile("1", "1") }, { [FUZZ]: longer }).fuzz_full).toBe(false);
  });

  it("#8061 runs the daily fuzz for a Duos driver edit, and leaves it off for a Duos test-only edit", () => {
    expect(editFor({ [DUOS]: duosFile("1", "1") }, { [DUOS]: duosFile("2", "1") }).fuzz_full).toBe(true);
    // Lines added above the tests, and a change on both sides.
    expect(editFor({ [DUOS]: duosFile("1", "1") }, { [DUOS]: `fn added() {}\n${duosFile("1", "1")}` }).fuzz_full).toBe(true);
    expect(editFor({ [DUOS]: duosFile("1", "1") }, { [DUOS]: duosFile("2", "2") }).fuzz_full).toBe(true);
    const edited = editFor({ [DUOS]: duosFile("1", "1") }, { [DUOS]: duosFile("1", "2") });
    expect(edited.fuzz_full).toBe(false);
    // The tools' own tests still run for it.
    expect(edited.rust_tools_wasm).toBe(true);
    // A file with no test module on a side counts whole.
    expect(changeFilesAnswer({ [DUOS]: duosFile("1", "1") }).fuzz_full).toBe(true);
    expect(editFor({ [DUOS]: duosFile("1", "1") }, { [DUOS]: "fn monitor() -> u32 { 1 }\n" }).fuzz_full).toBe(true);
  });

  it("#8061 trips the daily fuzz for a driver edit below an early test helper, and not for one inside the test module", () => {
    // The real fuzz.rs layout behind #8061: a #[cfg(test)] helper above the driver, the
    // boundary at `mod tests`. A test-only helper edit trips conservatively, the safe direction.
    const helperEdited = interleavedFile("1", "1").replace("{ seed }", "{ seed + 1 }");
    expect(editFor({ [FUZZ]: interleavedFile("1", "1") }, { [FUZZ]: helperEdited }).fuzz_full).toBe(true);
    // A driver edit below the helper (past the old first-#[cfg(test)] boundary) still trips.
    const driverEdited = interleavedFile("1", "1").replace("fn play_wave() -> u32 { 1 }", "fn play_wave() -> u32 { 2 }");
    expect(editFor({ [FUZZ]: interleavedFile("1", "1") }, { [FUZZ]: driverEdited }).fuzz_full).toBe(true);
    // An edit confined to the test module stays off.
    expect(editFor({ [FUZZ]: interleavedFile("1", "1") }, { [FUZZ]: interleavedFile("1", "2") }).fuzz_full).toBe(false);
  });

  it("#8061 pins each wave driver's computed boundary to its mod tests line", () => {
    for (const [path, module] of [
      [FUZZ, "pub(crate) mod tests {"],
      [DUOS, "mod tests {"],
    ] as const) {
      const lines = readFileSync(join(ROOT, path), "utf8").split("\n");
      // The same pattern scripts/ci-scope.sh's tests_at() greps for.
      const boundary = lines.findIndex((line) => /^(pub[^ ]* )?mod tests \{/.test(line)) + 1;
      expect(boundary, `${path} has a top-level mod tests`).toBeGreaterThan(0);
      expect(lines[boundary - 1], `${path}'s boundary`).toBe(module);
      // The trap: a #[cfg(test)] helper still sits above it, where the old first-marker
      // boundary would have narrowed coverage.
      expect(
        lines.slice(0, boundary - 1).some((line) => line === "#[cfg(test)]"),
        `${path} keeps a helper above its tests`,
      ).toBe(true);
    }
  });

  it("#6014 runs a spec three times when the diff adds it, e2e or component, and not when it edits one", () => {
    expect(answerFor("e2e/cypress/e2e/99-new-flow.cy.ts").e2e_new).toBe(true);
    expect(answerFor("e2e/cypress/component/new-panel.cy.tsx").e2e_new).toBe(true);
    const spec = "e2e/cypress/e2e/56-board-notices-overlay.cy.ts";
    const edited = editFor({ [spec]: "it('a', () => {});\n" }, { [spec]: "it('b', () => {});\n" });
    expect([edited.e2e, edited.e2e_new]).toEqual([true, false]);
    expect(answerFor("e2e/support/config.ts", "e2e/cypress/support/commands.ts", "e2e/cypress/e2e/notes.md").e2e_new).toBe(false);
    expect(answerFor(ENGINE, "apps/web/src/App.cy.tsx").e2e_new).toBe(false);
  });

  it("runs web, and nothing else, for infra/cloudflare.json, which the Worker's, the dashboard's and the deploy's config tests read", () => {
    expect(onFor("infra/cloudflare.json")).toEqual(["full", "web"]);
  });
  it("runs the server's group, and nothing else, for infra/supabase.json, which export_config.rs reads", () => {
    expect(onFor("infra/supabase.json")).toEqual(["full", "rust_server"]);
  });

  // One path per pattern of the script's crate map.
  const GROUPS: [string, (typeof RUST)[number][]][] = [
    ["crates/server/.env.example", ["rust_server", "rust_tools_wasm"]],
    ["crates/engine/src/reduce.rs", [...RUST]],
    ["crates/cards/catalog.json", [...RUST]],
    ["crates/ai/src/decide.rs", ["rust_server", "rust_ai", "rust_ai_slow", "rust_tools_wasm", "rust_sims"]],
    ["crates/server/src/api/queue.rs", ["rust_server"]],
    ["crates/server/migrations/0068_v0_5_retcon.sql", ["rust_server", "rust_tools_wasm"]],
    // The server binary holds these tests' helpers to tests/support/ (#2385).
    ["crates/server/tests/api/queue.rs", ["rust_server"]],
    ["crates/server/tests/store/contract.rs", ["rust_server"]],
    ["crates/tools/src/fuzz.rs", ["rust_tools_wasm", "rust_sims"]],
    ["crates/wasm/src/lib.rs", ["rust_tools_wasm", "rust_sims"]],
    // The shared crate (#3098): built by the server and the WASM bodies.
    ["crates/shared/src/series.rs", ["rust_server", "rust_tools_wasm", "rust_sims"]],
    ["crates/scratch/src/lib.rs", [...RUST]],
    // Export tests write it; jackioh-wasm-core's constants test reads engineConfig.ts (#3093).
    ["apps/web/src/wire/generated/Action.ts", ["rust_engine", "rust_server", "rust_tools_wasm"]],
    ["docs/radiant-audit.md", ["rust_cards"]],
    // The tools' acceptance test reads each set brief's banner (#6054).
    ["docs/meditative-set.md", ["rust_tools_wasm"]],
    ["docs/classic-sets.md", ["rust_tools_wasm"]],
    ["spec/07-tokens.md", ["rust_cards"]],
    ["spec/01-overview.md", ["rust_cards"]],
    // §8: radiant_stats.rs reads each note; acceptance holds the list to the folder.
    ["spec/08-catalog/8.10-stinkyscape.md", ["rust_cards", "rust_tools_wasm"]],
    ["e2e/support/config.ts", ["rust_server"]],
    // The tools' README check reads the cited e2e specs, so their files run its group (#4449).
    ["e2e/cypress/e2e/01-hotseat-full-game.cy.ts", ["rust_tools_wasm"]],
    ["e2e/cypress/e2e/13-practice-vs-ai.cy.ts", ["rust_tools_wasm"]],
    ["apps/web/.env.production", ["rust_tools_wasm"]],
    ["packages/engine/src/x.ts", ["rust_tools_wasm"]],
    ["apps/server/src/x.ts", ["rust_tools_wasm"]],
    ["ladder/x.ts", ["rust_tools_wasm"]],
    ["training/history/sweep-2026-10-12.md", ["rust_tools_wasm"]],
    // R1994000: `stats report --games`'s test reads the notebooks' records.
    ["analysis/fixtures/games.report.json", ["rust_tools_wasm"]],
    ["analysis/fixtures/dev-40.jsonl", ["rust_tools_wasm"]],
    // R5289000: acceptance.rs's `format-json --check` reads these.
    ["analysis/fixtures/dev-40.report.json", ["rust_tools_wasm"]],
    ["apps/web/src/audio/voice-manifest.json", ["rust_tools_wasm"]],
    // The tools' export_card_text.rs writes it from crates/cards/card-text.yaml (#2498).
    ["apps/web/src/audio/voice-text.json", ["rust_tools_wasm"]],
    // R5194002: the same test holds its whenever sounds to the scripts' trigger conditions.
    ["apps/web/src/audio/card-audio.json5", ["rust_tools_wasm"]],
    // The tools' export_card_modes.rs writes it from the card scripts (#2646).
    ["apps/web/src/game/cardModes.json", ["rust_tools_wasm"]],
    // acceptance.rs holds §15's constants to the run's config.rs (B33).
    ["spec/15-dungeon-run.md", ["rust_tools_wasm"]],
    ["spec/README.md", ["rust_tools_wasm"]],
    // The shard counts of ci.yml's sharded jobs (#3072): a count it changes runs its group.
    ["scripts/ci-shards.toml", [...RUST]],
    // The super run's limits (#6079): the tools' fuzz tests hold the day's seeds to them (R6079000).
    ["scripts/super-limits.toml", ["rust_tools_wasm", "rust_sims"]],
    // acceptance holds the map to `cargo metadata`.
    ["crates/server/Cargo.toml", ["rust_server", "rust_tools_wasm"]],
    ["crates/ai/Cargo.toml", ["rust_server", "rust_ai", "rust_ai_slow", "rust_tools_wasm", "rust_sims"]],
    ["scripts/build-wasm.sh", ["rust_tools_wasm"]], // #6298's shellcheck lint
  ];
  const groups = (...files: string[]): Name[] => onFor(...files).filter((name) => (RUST as readonly Name[]).includes(name));
  for (const [file, expected] of GROUPS) {
    it(`runs each Rust test group for the crates it builds on and the files its tests read: ${file}`, () => {
      expect(groups(file), file).toEqual(expected);
    });
  }
  it.each([
    "apps/web/src/main.tsx",
    "e2e/cypress/e2e/02-prompts.cy.ts",
    "docs/architecture.md",
    "spec/rulings/R0195.md",
    "SPEC.md",
    "wrangler.jsonc",
    "apps/edge/src/index.ts",
    "infra/github.json",
  ])("runs no Rust test group for %s, which no Rust test reads, unless something else turns them on", (file) => {
    expect(groups(file), file).toEqual([]);
    expect(groups(ENGINE, file), `engine + ${file}`).toEqual([...RUST]);
  });

  it("#9215 plays no simulated game for what only acceptance.rs reads", () => {
    const sims = (contents: Record<string, string>): boolean => {
      const { base, head } = changeFiles(contents);
      return lines(base, head).rust_sims;
    };
    expect(sims({ "crates/server/src/x.rs": "// a note\ntracing::info!(%password);\n" })).toBe(false);
    expect(sims({ "apps/web/src/x.ts": "// a note\n", "crates/tools/comment-density.json": "{}\n", "crates/tools/README.md": "x\n" })).toBe(false);
    expect(sims({ "crates/tools/tests/acceptance.rs": "// a note\n" })).toBe(true);
    expect(answerFor("crates/tools/README.md").rust_tools_wasm).toBe(true);
    expect(answerFor("crates/tools/comment-density.json").rust_tools_wasm).toBe(true);
    expect(answerFor("scripts/failures.py").rust_sims).toBe(true);
  });

  it("runs the tools group when a diff adds a line acceptance.rs's scans read", () => {
    const tools = (contents: Record<string, string>): boolean => {
      const { base, head } = changeFiles(contents);
      return lines(base, head).rust_tools_wasm;
    };
    expect(tools({ "crates/server/src/x.rs": 'const X: &str = include_str!("x.json");\n' })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": 'const X: &[u8] = include_bytes!("x.bin");\n' })).toBe(true);
    expect(tools({ "crates/server/tests/api/x.rs": "let s = std::fs::read_to_string(path);\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": 'const X: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/x.json");\n' })).toBe(true);
    expect(tools({ "apps/web/src/x.test.ts": 'const t = readFileSync(join(ROOT, "x.json"), "utf8");\n' })).toBe(true);
    // acceptance.rs holds every ignore to the daily form (super.yml's daily tests).
    expect(tools({ "crates/server/src/x.rs": '#[test]\n#[ignore = "daily: a sweep"]\nfn x() {}\n' })).toBe(true);
    // acceptance.rs holds every `preview_sets(&[…])` to a set that has not shipped (R1420, #2257).
    expect(tools({ "crates/server/tests/x.rs": "let _preview = preview_sets(&[SetName::Boss]);\n" })).toBe(true);
    // acceptance.rs holds comment density to its ceiling (#5312).
    expect(tools({ "apps/web/src/x.ts": "// a note\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "/* a note */\n" })).toBe(true);
    // A line added to a block or JSDoc comment starts with `*` and holds no marker.
    expect(tools({ "apps/web/src/x.ts": " * more words of a doc comment\n" })).toBe(true);
    expect(tools({ "apps/web/src/x.test.ts": "export const x = 1;\n" })).toBe(false);
    expect(tools({ "crates/server/src/x.rs": "pub const X: u32 = 1;\n" })).toBe(false);
    expect(tools({ "docs/x.json": "readFileSync(\n" })).toBe(false);
  });

  it("runs the tools group when a diff adds a line under crates/server/src that R5715000's password scan reads (#5863)", () => {
    const tools = (contents: Record<string, string>): boolean => {
      const { base, head } = changeFiles(contents);
      return lines(base, head).rust_tools_wasm;
    };
    expect(tools({ "crates/server/src/x.rs": "tracing::info!(%password);\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "let p = req.Password;\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "#[derive(Debug)]\n" })).toBe(true);
    expect(tools({ "apps/web/src/x.ts": "console.log(password);\n" })).toBe(false);
    expect(tools({ "crates/server/tests/x.rs": "let password = 1;\n" })).toBe(false);
    expect(tools({ "crates/server/src/x.rs": "pub const X: u32 = 1;\n" })).toBe(false);
  });

  it("runs the tools group when a diff adds a line under crates/server/src that runs SQL, which acceptance.rs holds to db_store (#8554)", () => {
    const tools = (contents: Record<string, string>): boolean => {
      const { base, head } = changeFiles(contents);
      return lines(base, head).rust_tools_wasm;
    };
    expect(tools({ "crates/server/src/x.rs": 'sqlx::query("delete from t")\n' })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "let n = sqlx::query_scalar::<_, i64>(SQL);\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "sqlx::raw_sql(SQL)\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "use sqlx::Executor;\n" })).toBe(true);
    expect(tools({ "crates/server/src/x.rs": "    use sqlx::{\n" })).toBe(true);
    expect(tools({ "crates/server/tests/x.rs": 'sqlx::query("delete from t")\n' })).toBe(false);
    expect(tools({ "crates/server/src/x.rs": "let pool = sqlx::postgres::PgPoolOptions::new();\n" })).toBe(false);
  });

  it("#7244 runs the tools group when a diff adds a line naming an invariant range, which its scan reads", () => {
    const tools = (contents: Record<string, string>): boolean => {
      const { base, head } = changeFiles(contents);
      return lines(base, head).rust_tools_wasm;
    };
    // The en dash is an escape and the hyphen range is concatenated, so this file holds no
    // literal range for acceptance.rs's own scan.
    const enDash = "The I1\u2013I29 invariants hold.\n";
    const hyphen = `The I1-${"I29"} invariants hold.\n`;
    expect(tools({ "docs/architecture.md": enDash })).toBe(true);
    expect(tools({ "spec/02-core-systems.md": hyphen })).toBe(true);
    expect(tools({ "docs/architecture.md": "Some words about the design.\n" })).toBe(false);
  });

  it("runs the tools group when a diff removes code from a source the comment-density ratchet counts (#5312)", () => {
    // Shortening code alone raises density.
    const SRC = ["apps/web/src/x.ts", "crates/server/src/x.rs", "apps/web/src/x.test.ts"];
    const original = "// a note\nexport const a = 1;\nexport const b = 2;\n";
    const edit = (file: string, text: string): boolean => {
      git("checkout", "-q", "-b", "scope-density", "base");
      try {
        mkdirSync(dirname(join(repo, file)), { recursive: true });
        writeFileSync(join(repo, file), original);
        git("add", "-A");
        git("commit", "-q", "-m", "source");
        const before = git("rev-parse", "HEAD");
        writeFileSync(join(repo, file), text);
        git("add", "-A");
        git("commit", "-q", "-m", "edit");
        return lines(before, git("rev-parse", "HEAD")).rust_tools_wasm;
      } finally {
        git("checkout", "-q", "-f", "main");
        git("branch", "-q", "-D", "scope-density");
      }
    };
    for (const file of SRC) {
      expect(edit(file, "// a note\nexport const a = 1;\n"), `${file} drops a line of code`).toBe(true);
      expect(edit(file, "// a note\nexport const a = 1;\nexport const b = 22;\n"), `${file} changes a line of code`).toBe(true);
      expect(edit(file, "export const a = 1;\nexport const b = 2;\n"), `${file} drops a comment`).toBe(false);
      expect(edit(file, `${original}export const c = 3;\n`), `${file} adds code`).toBe(false);
    }
  });

  // #4094: what `patches ship` (v0.6.6d, #4089) wrote.
  const SHIP = [
    "crates/cards/patches/card_metrics/v0.6.6d.json",
    "crates/cards/patches/patches.json",
    "crates/cards/patches/pending/tag-scan.json",
    "crates/cards/patches/shipped.json",
    "crates/cards/patches/deltas/v0.6.6d.json",
    "crates/cards/patches/order.json",
    "crates/server/.env.example",
  ];
  const SHIP_ON: Name[] = ["full", "rust_cards_lib", "rust_cards", "rust_server", "rust_tools_wasm", "rust_sims"];

  it("#4094 runs only the cards, server and tools groups for a patches ship diff", () => {
    expect(onFor(...SHIP)).toEqual(SHIP_ON);
    const answer = answerFor(...SHIP);
    for (const line of ["e2e", "web", "web_promote", "rust_ai", "rust_ai_slow", "rust_engine", "rust_engine_rules", "clippy", "db", "db_deploy"] as const) {
      expect(answer[line], line).toBe(false);
    }
  });

  it("#4094 turns web on for a ship that changes apps/web/.env.production, and e2e stays off", () => {
    const files = [...SHIP, "apps/web/.env.production"];
    expect(onFor(...files)).toEqual([...SHIP_ON, "web"]);
    expect(answerFor(...files).e2e).toBe(false);
  });

  it("#4094 treats a patches cut's files the same way", () => {
    const cut = [
      "crates/cards/patches/deltas/v0.6.7.json",
      "crates/cards/patches/patches.json",
      "crates/cards/patches/shipped.json",
      "crates/cards/patches/index.json",
      "crates/cards/patches/card_metrics/v0.6.7.json",
      "crates/cards/patches/records/v0.6.7.json",
      "crates/server/.env.example",
    ];
    expect(onFor(...cut)).toEqual(SHIP_ON);
  });

  it("#4094 scopes a ship plus one unrelated file as it does without the ship case", () => {
    const engine = "crates/engine/src/state.rs";
    const answer = answerFor(...SHIP, engine);
    for (const line of ["full", "clippy", "web", "e2e", "db_deploy", ...RUST] as const) {
      expect(answer[line], line).toBe(true);
    }
    expect(answer).toEqual(answerFor(engine, "crates/cards/patches/deltas/v0.6.6d.json", "crates/server/.env.example"));
    expect(answerFor("crates/cards/patches/aliases.json", ...SHIP).e2e).toBe(true);
    expect(answerFor("apps/web/src/main.tsx", ...SHIP).e2e).toBe(true);
  });

  it("#4094 leaves a diff without both patches.json and shipped.json on today's scope", () => {
    const partial = answerFor("crates/cards/patches/deltas/v0.6.6d.json", "crates/cards/patches/patches.json");
    expect(partial.e2e).toBe(true);
    expect(partial.rust_ai).toBe(true);
    const env = answerFor("crates/server/.env.example");
    expect(env.db_deploy).toBe(true);
    expect(env.e2e).toBe(true);
  });
});

// The paths the web's and the client's sources name

const TOP = new Set(readdirSync(ROOT));
/** Web and e2e already run for everything under these. */
const NOT_NAMED = new Set([".git", "node_modules", "apps", "e2e", "target"]);
const SOURCE = /\.(ts|tsx|mjs|js)$/;
const SKIP_DIRS = new Set(["node_modules", "dist", "pkg", ".vite"]);
/** Directories a named directory's file walk leaves out. */
const NOT_LISTED = new Set([...SKIP_DIRS, ".git", "target"]);
const TOKENS = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\]|\\.)*)`/g;

function sourcesUnder(root: string): string[] {
  const stat = statSync(join(ROOT, root), { throwIfNoEntry: false });
  if (stat === undefined) return [];
  if (!stat.isDirectory()) return SOURCE.test(root) ? [root] : [];
  return readdirSync(join(ROOT, root), { withFileTypes: true }).flatMap((entry) => {
    if (entry.isDirectory()) return SKIP_DIRS.has(entry.name) ? [] : sourcesUnder(posix.join(root, entry.name));
    return SOURCE.test(entry.name) ? [posix.join(root, entry.name)] : [];
  });
}

/** The repository path a string literal names, read the ways a source may mean it. */
function readings(file: string, literal: string): string[] {
  if (!literal.startsWith(".")) return [literal];
  const out: string[] = [];
  // Against the file's own directory.
  const resolved = posix.normalize(posix.join(posix.dirname(file), literal));
  if (!resolved.startsWith("../")) out.push(resolved);
  // Cypress's `cy.readFile("../…")` is relative to e2e/.
  out.push(literal.replace(/^(\.\.?\/)+/, ""));
  return out;
}

function filesUnder(dir: string): string[] {
  return readdirSync(join(ROOT, dir), { withFileTypes: true }).flatMap((entry) => {
    const path = posix.join(dir, entry.name);
    if (entry.isDirectory()) return NOT_LISTED.has(entry.name) ? [] : filesUnder(path);
    return [path];
  });
}

const SKIPPED_FN = /^skipped\(\) \{\n[\s\S]*?\n\}$/m.exec(readFileSync(SCRIPT, "utf8"))?.[0];

/** Skip-listed paths among `files`, by the script's `skipped()` in one process (a repo per file would not finish). */
function skipListed(files: string[]): string[] {
  if (SKIPPED_FN === undefined) throw new Error("scripts/ci-scope.sh no longer declares `skipped() {…}` as ci-scope.test.ts reads it");
  const run = spawnSync("sh", ["-c", `${SKIPPED_FN}\nwhile IFS= read -r file; do if skipped "$file"; then echo "$file"; fi; done`], {
    // `read` drops a last line without a newline.
    input: `${files.join("\n")}\n`,
    encoding: "utf8",
  });
  if (run.status !== 0) throw new Error(`skipped() failed: ${run.stderr}`);
  return run.stdout.split("\n").filter((line) => line !== "");
}

function named(reading: string, literal: string): { path: string; dir?: string } | undefined {
  const path = stripTrailingSlashes(posix.normalize(reading.replaceAll("*", "x")));
  const first = path.split("/")[0] ?? "";
  if (!TOP.has(first) || NOT_NAMED.has(first) || /\s/.test(path)) return undefined;
  const stat = statSync(join(ROOT, path), { throwIfNoEntry: false });
  if (!literal.includes("/") && !(stat?.isFile() ?? false)) return undefined;
  return stat?.isDirectory() ? { path: `${path}/x`, dir: path } : { path };
}

function noted(map: Map<string, string[]>, key: string, file: string): void {
  const files = map.get(key) ?? [];
  if (!files.includes(file)) files.push(file);
  map.set(key, files);
}

/** `paths`: each path a source names (a directory as `<dir>/x`). `listed`: skip-listed files under a named directory. */
type Named = { paths: Map<string, string[]>; listed: Map<string, string[]> };

function namedPaths(roots: string[], keep: (file: string) => boolean): Named {
  const paths = new Map<string, string[]>();
  const dirs = new Map<string, string[]>();
  const listed = new Map<string, string[]>();
  for (const file of roots.flatMap(sourcesUnder).filter(keep)) {
    for (const match of readFileSync(join(ROOT, file), "utf8").matchAll(TOKENS)) {
      const literal = match[1] ?? match[2] ?? match[3];
      if (literal === undefined || literal.includes("${")) continue;
      for (const reading of readings(file, literal)) {
        const hit = named(reading, literal);
        if (hit === undefined) continue;
        noted(paths, hit.path, file);
        if (hit.dir !== undefined) noted(dirs, hit.dir, file);
      }
    }
  }
  for (const [dir, sources] of dirs) {
    for (const path of skipListed(filesUnder(dir))) for (const source of sources) noted(listed, path, source);
  }
  return { paths, listed };
}

/** apps/web, apps/edge and apps/admin sources. ci-scope, build-wasm-cache, server-image and
 * deploy-rollback tests name paths only as data for throwaway repos (their real reads run web anyway). */
const DATA_ONLY = [
  "apps/web/src/net/ci-scope.test.ts",
  "apps/web/src/net/build-wasm-cache.test.ts",
  "apps/web/src/net/server-image.test.ts",
  "apps/web/src/net/deploy-rollback.test.ts",
];
const WEB = namedPaths(
  [
    "apps/web/src",
    "apps/web/scripts",
    "apps/web/vite.config.ts",
    "apps/web/vitest.config.ts",
    "apps/web/static-pages.ts",
    "apps/edge/src",
    "apps/admin/src",
    "apps/admin/worker",
    "apps/admin/headers.test.ts",
    "apps/admin/build.test.ts",
    "apps/admin/wrangler.test.ts",
  ],
  (file) => !DATA_ONLY.includes(file),
);
/** What e2e smoke's client build and specs read. */
const E2E = namedPaths(
  ["e2e", "apps/web/vite.config.ts", "apps/web/static-pages.ts", "apps/web/src"],
  (file) => !(file.startsWith("apps/web/src/") && (/\.test\.tsx?$/.test(file) || file.startsWith("apps/web/src/test/"))),
);

describe("scripts/ci-scope.sh against the paths the sources name", () => {
  it("finds the paths it must, so a scan that broke cannot pass empty", () => {
    expect([...WEB.paths.keys()]).toEqual(
      expect.arrayContaining([
        "crates/server/src/env.rs",
        "crates/engine/tests/fixtures/code-input-cases.json",
        "infra/cloudflare.json",
        ".github/workflows/x",
      ]),
    );
    expect([...E2E.paths.keys()]).toEqual(expect.arrayContaining(["crates/cards/catalog.json"]));
  });

  it("#5002 reads the skip list from the script, so a directory's skip-listed files are found", () => {
    expect(WEB.paths.get(".github/workflows/x")).toContain("apps/web/src/net/env-production.test.ts");
    expect(filesUnder(".github/workflows")).toEqual(expect.arrayContaining(READ_WORKFLOWS));
    expect(skipListed(READ_WORKFLOWS)).toEqual([]);
    expect(
      skipListed(["bot/harness/state.py", ".github/workflows/ci.yml", "CLAUDE.md", "training/README.md", "training/history/improve.jsonl"]),
    ).toEqual(["bot/harness/state.py", "CLAUDE.md", "training/README.md"]);
    // A `read` without a trailing newline would drop the last path.
    expect(skipListed(["CLAUDE.md"])).toEqual(["CLAUDE.md"]);
    expect(skipListed([".github/workflows/ci.yml", "bot/harness/state.py"])).toEqual(["bot/harness/state.py"]);
  });

  // A skip-listed path (`bot/…`) leaves every line off.
  for (const [line, { paths, listed }] of [
    ["web", WEB],
    ["e2e", E2E],
  ] as const) {
    for (const [path, files] of paths) {
      it(`runs ${line} for ${path}, which ${files.join(", ")} names`, () => {
        const answer = answerFor(path);
        expect(!answer.full || answer[line]).toBe(true);
      });
    }
    // #5002: a source listing a directory may open any file in it.
    for (const [path, files] of listed) {
      it(`runs ${line} for ${path}, on the skip list in a directory that ${files.join(", ")} names`, () => {
        const answer = answerFor(path);
        expect(answer.full && answer[line], `${path} is on scripts/ci-scope.sh's skip list: take it off`).toBe(true);
      });
    }
  }
});
