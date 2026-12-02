// apps/web/.env.production and .env.staging, committed so no host holds the builds' settings
// (promote-production.yml and deploy-staging.yml build from them). Each ships to every browser, so it may
// hold only public variables, and the hosts it names must be ones its build's CSP lets the page reach.

import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import { connectSources } from "../../static-pages.ts";
import { GOOGLE_CLIENT_ID_PATTERN } from "./auth.ts";
import { originOf } from "./navigate.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const WEB = join(HERE, "../..");
const ROOT = join(WEB, "../..");

/** `PUBLIC_ENV_VARS` in crates/server/src/env.rs, the variables a browser bundle may carry. */
const PUBLIC = [
  "VITE_SUPABASE_URL",
  "VITE_SUPABASE_PUBLISHABLE_KEY",
  "VITE_SERVER_HTTP_URL",
  "VITE_SERVER_WS_URL",
  "VITE_SITE_ORIGIN",
  "VITE_CATALOG_VERSION",
  // R666: provider names only; set once a provider is set up in the Supabase dashboard.
  "VITE_AUTH_OAUTH_PROVIDERS",
  // R2983000: Google's web client ID, which Google's own button ships to every page; never its secret.
  "VITE_GOOGLE_CLIENT_ID",
];

/** What a secret looks like: Supabase's secret key, a service role, a database URL, a key file, Google's client secret. */
const SECRET = /sb_secret_|service_role|postgres(ql)?:\/\/|-----BEGIN|GOCSPX-/u;

/**
 * Each build's file, the address it is served from, its Supabase project and the wrangler.jsonc
 * environment its server runs in. Production and staging have a project each (docs/deploy-cloudflare.md
 * section 8): JackiOh-Production and JackiOh-Staging, the original one.
 */
const BUILDS = [
  { file: ".env.production", site: "https://jackioh.com", supabase: "https://fuzpvmjdejvbjcarypyi.supabase.co", env: null },
  { file: ".env.staging", site: "https://staging.jackioh.com", supabase: "https://exmjdaswedxhnzmpzqrq.supabase.co", env: "staging" },
] as const;

type Vars = { vars?: Record<string, string> };
const wrangler = JSON5.parse<Vars & { env?: Record<string, Vars> }>(readFileSync(join(ROOT, "wrangler.jsonc"), "utf8"));

function entries(file: string): [string, string][] {
  return readFileSync(join(WEB, file), "utf8")
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("#"))
    .map((line) => {
      const at = line.indexOf("=");
      return [line.slice(0, at), line.slice(at + 1)];
    });
}

for (const { file, site, supabase } of BUILDS) {
  describe(`apps/web/${file}`, () => {
    it("holds only public VITE_ settings, and nothing shaped like a secret", () => {
      for (const [key, value] of entries(file)) {
        expect(PUBLIC, key).toContain(key);
        expect(value, key).not.toMatch(SECRET);
      }
      // The server's own list (PUBLIC_ENV_VARS in the Rust env parser) says the same names are public.
      const server = readFileSync(join(ROOT, "crates/server/src/env.rs"), "utf8");
      for (const [key] of entries(file)) expect(server, key).toContain(`"${key}"`);
    });

    it("names its own site, its server on the site's own origin, and the Supabase project", () => {
      const values = Object.fromEntries(entries(file));
      expect(values["VITE_SITE_ORIGIN"]).toBe(site);
      // wrangler.jsonc sends /api/* and /ws/* to the server, on the address the site is served from.
      expect(values["VITE_SERVER_HTTP_URL"]).toBe(site);
      expect(values["VITE_SERVER_WS_URL"]).toBe(`wss://${new URL(site).host}/ws/match`);
      expect(values["VITE_SUPABASE_URL"]).toBe(supabase);
      // The publishable key, which Supabase makes to ship to browsers; a secret key fails the test above.
      expect(values["VITE_SUPABASE_PUBLISHABLE_KEY"]).toMatch(/^sb_publishable_[A-Za-z0-9_-]+$/u);
    });

    it("names only hosts its build's CSP lets the page reach: its own origin ('self'), its sockets and Supabase", () => {
      const values = Object.fromEntries(entries(file));
      const origin = originOf(values["VITE_SITE_ORIGIN"]);
      const sources = connectSources(origin, values["VITE_SUPABASE_URL"]).split(" ");
      expect(new URL(values["VITE_SERVER_HTTP_URL"] ?? "").origin, "the API is 'self'").toBe(origin);
      expect(sources).toContain("'self'");
      for (const key of ["VITE_SUPABASE_URL", "VITE_SERVER_WS_URL"]) {
        const reached = new URL(values[key] ?? "").origin;
        expect(sources, `${key}: connect-src must allow ${reached}`).toContain(reached);
      }
    });
  });
}

describe("R2983000 the builds' Google client ID", () => {
  const CLIENT_ID = "1234567890-abcdefghijklmnop.apps.googleusercontent.com";

  it("R2983000 each build names one, empty or shaped like a Google client ID", () => {
    for (const { file } of BUILDS) {
      const values = Object.fromEntries(entries(file));
      expect(Object.keys(values), file).toContain("VITE_GOOGLE_CLIENT_ID");
      const value = values["VITE_GOOGLE_CLIENT_ID"] ?? "";
      // Empty until a person fills it in from issue #2983: R666's redirect signs in meanwhile.
      if (value !== "") expect(value, file).toMatch(GOOGLE_CLIENT_ID_PATTERN);
    }
  });

  it("R2983000 refuses anything shaped like a secret", () => {
    for (const secret of ["GOCSPX-abcdefghijklmnop", "sb_secret_abc", `${CLIENT_ID} GOCSPX-abc`, `${CLIENT_ID}x=1`, " "]) {
      expect(GOOGLE_CLIENT_ID_PATTERN.test(secret), secret).toBe(false);
    }
    expect("GOCSPX-abcdefghijklmnop").toMatch(SECRET);
    expect(GOOGLE_CLIENT_ID_PATTERN.test(CLIENT_ID)).toBe(true);
    expect(CLIENT_ID).not.toMatch(SECRET);
  });
});

describe("the two builds' Supabase projects", () => {
  it("are two, so nothing staging writes reaches a player's account", () => {
    const [production, staging] = BUILDS.map(({ file }) => Object.fromEntries(entries(file))["VITE_SUPABASE_URL"]);
    expect(production).not.toBe(staging);
  });

  it("are each its own server's, in wrangler.jsonc: the server checks sign-ins against the project the page signed in with", () => {
    for (const { file, env } of BUILDS) {
      const vars = (env === null ? wrangler : wrangler.env?.[env])?.vars ?? {};
      expect(vars["SUPABASE_URL"], file).toBe(Object.fromEntries(entries(file))["VITE_SUPABASE_URL"]);
    }
  });
});

const WORKFLOWS = join(ROOT, ".github/workflows");
const workflowText = (file: string): string => readFileSync(join(WORKFLOWS, file), "utf8");
const workflowFiles = readdirSync(WORKFLOWS).filter((file) => file.endsWith(".yml"));

/** training/file-day.sh: a gather day's filing into both projects' statistics (R5363000). */
const FILING_DAY = join(ROOT, "training/file-day.sh");
/** training/file-production.sh: a finished gather run's filing into production's (R5335000), kept for
 * the runs from before R5363000. */
const FILING_PRODUCTION = join(ROOT, "training/file-production.sh");
/** training/file-staging.sh: a run from before R5363000 into staging again, a file at a time (R5664000). */
const FILING_STAGING = join(ROOT, "training/file-staging.sh");
/** training/gather-due.sh: the closed gather days due for filing, and the late ones (R5664000). */
const GATHER_DUE = join(ROOT, "training/gather-due.sh");
/** training/gather-alert.sh: the gather lane's one open issue for a person (R5664000). */
const GATHER_ALERT = join(ROOT, "training/gather-alert.sh");
const runsFiling = (text: string): boolean => /\bsh "?\S*training\/file-(?:day|production|staging)\.sh"? /u.test(text);
/** The secrets a workflow hands a database address from. */
const databaseSecrets = (text: string): Set<string> =>
  new Set([...text.matchAll(/DATABASE_URL: \$\{\{ secrets\.([A-Z_]+) \}\}/gu)].map((match) => match[1] ?? ""));

/** The retired training lanes' workflows (R4701000), which #4701 removed. */
const RETIRED = ["learn.yml", "learn-set.yml", "selfplay.yml", "selfplay-shards.yml"];
/** The scripts that ran them, by bare name: a path with its directory would read to ci-scope.test.ts
 * as a file this test opens, and none of them is opened or exists. */
const RETIRED_SCRIPTS = ["loop.sh", "retrain.sh", "learn-promote.sh"];

describe("R4701000 no workflow runs a retired training lane", () => {
  it("leaves gather.yml the one development lane: no learn or self-play workflow, and none names one or the scripts that ran them", () => {
    for (const gone of RETIRED) expect(workflowFiles, gone).not.toContain(gone);
    for (const file of workflowFiles) {
      for (const name of [...RETIRED, ...RETIRED_SCRIPTS]) {
        expect(workflowText(file), `${file} names ${name}`).not.toContain(name);
      }
    }
  });
});

describe("R1933001 the development lanes' games reach both projects' card statistics", () => {
  it("R1933001 files development records only from the gather lane's daily filing, through its own script", () => {
    const importers = workflowFiles.filter((file) => workflowText(file).includes("jackioh-server stats-import") || runsFiling(workflowText(file)));
    expect(importers.sort()).toEqual(["gather-production.yml"]);
    for (const file of importers) {
      expect(runsFiling(workflowText(file)), file).toBe(true);
      expect(workflowText(file), file).not.toMatch(/DATABASE_URL=\S+ \S*jackioh-server stats-import/u);
    }
  });

  it("R5363000 gather.yml plays and keeps its files, and files nothing itself", () => {
    const gather = workflowText("gather.yml");
    expect(databaseSecrets(gather)).toEqual(new Set());
    expect(gather).not.toContain("DATABASE_URL");
    expect(gather).not.toContain("stats-import");
    expect(runsFiling(gather)).toBe(false);
    // The files stay the run's artifacts, and the filing finds the runs that leave them by this marker.
    expect(gather).toContain("actions/upload-artifact@v4");
    expect(gather).toMatch(/^ {2}GATHER_FILING: "daily"$/mu);
    expect(workflowText("gather-production.yml")).toContain(`grep -q '^  GATHER_FILING: "daily"$'`);
  });

  it("R5363000 the filing takes each finished gather day once, into staging's and production's, a batch to a version", () => {
    const daily = workflowText("gather-production.yml");
    expect(databaseSecrets(daily)).toEqual(new Set(["STATS_IMPORT_DATABASE_URL", "PRODUCTION_STATS_IMPORT_DATABASE_URL"]));
    // Once a day, on a schedule of its own.
    expect([...daily.matchAll(/^ {4}- cron: "(\d+) (\d+) \* \* \*"$/gmu)]).toHaveLength(1);
    // Only a day that is over, with no gather run of it still going, is filed, whole.
    expect(daily).toContain(`{ echo "$today"; awk '$4 != "completed" { print $5 }'`);
    expect(daily).toMatch(/\bsh training\/file-day\.sh target\/release\/jackioh-server "\$day" /u);
    // A run from before R5363000 filed its files into staging as it played; production takes it as a run (R5335000).
    expect(daily).toContain('git show "$sha:.github/workflows/gather.yml"');
    expect(daily).toContain("grep -q PRODUCTION_STATS_IMPORT_DATABASE_URL");
    expect(daily).toMatch(/\bsh training\/file-production\.sh target\/release\/jackioh-server "\$id" "\$dir"/u);
    const script = readFileSync(FILING_DAY, "utf8");
    expect(script).toContain("PRODUCTION_STATS_IMPORT_DATABASE_URL:-");
    expect(script).toMatch(/DATABASE_URL=\$3 "\$server" stats-import --totals-only --batch-name "gather-day:\$day:\$patch" "\$1"/u);
  });

  it("R5363000 file-day.sh folds a day's records once a version in each database that has an address, in one call", () => {
    const dir = mkdtempSync(join(tmpdir(), "file-day-"));
    // A stand-in for jackioh-server: it keeps what each call was asked and how many records it was given.
    const server = join(dir, "server");
    writeFileSync(server, `#!/bin/sh\necho "$DATABASE_URL $1 $2 $3 $4 $(wc -l < "$5")" >> "${dir}/calls"\n`);
    chmodSync(server, 0o755);
    const parts = join(dir, "day");
    mkdirSync(join(parts, "100"), { recursive: true });
    mkdirSync(join(parts, "101"), { recursive: true });
    const record = (n: number, patch: string): string => JSON.stringify({ id: `dev:${patch}:gather:${n}`, patch });
    writeFileSync(join(parts, "100", "a.jsonl"), `${[record(1, "0.9.1"), record(2, "0.9.1")].join("\n")}\n`);
    writeFileSync(join(parts, "100", "b.jsonl"), record(3, "0.9.1")); // no final newline
    writeFileSync(join(parts, "101", "a.jsonl"), `${[record(4, "0.9.2"), record(5, "0.9.2")].join("\n")}\n`);
    execFileSync("sh", [FILING_DAY, server, "2026-11-29", parts], {
      env: { ...process.env, STATS_IMPORT_DATABASE_URL: "staging", PRODUCTION_STATS_IMPORT_DATABASE_URL: "production" },
    });
    expect(readFileSync(join(dir, "calls"), "utf8").trim().split("\n")).toEqual([
      "staging stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.1 3",
      "production stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.1 3",
      "staging stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.2 2",
      "production stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.2 2",
    ]);
  });

  it("R5335000 still files a gather run from before R5363000 into production's as one batch named for the run", () => {
    const script = readFileSync(FILING_PRODUCTION, "utf8");
    expect(script).toMatch(/^url=\$\{PRODUCTION_STATS_IMPORT_DATABASE_URL:\?/mu);
    expect(script).toMatch(/DATABASE_URL=\$url "\$server" stats-import --totals-only --batch-name "gather-run:\$run" "\$joined"/u);
  });

  it("R5664000 gather-due.sh starts the filing of a day as it closes, and names a day still unfiled six hours after it closed", () => {
    const dir = mkdtempSync(join(tmpdir(), "gather-due-"));
    const at = (iso: string): number => Date.parse(iso) / 1000;
    const run = (id: number, status: string, started: string, updated: string): object => ({
      id,
      status,
      run_started_at: started,
      created_at: started,
      updated_at: updated,
    });
    const due = (runs: object[], filings: object[], now: string, self: number): string[] => {
      writeFileSync(join(dir, "runs.json"), JSON.stringify(runs));
      writeFileSync(join(dir, "filings.json"), JSON.stringify(filings));
      const out = execFileSync("sh", [GATHER_DUE, join(dir, "runs.json"), join(dir, "filings.json"), String(at(now)), String(self), String(6 * 3600)], {
        encoding: "utf8",
      });
      return out.trim().split("\n").filter(Boolean);
    };
    const runs = [
      // 30 Nov's last run ends at 01:10 on 1 Dec, which closes the day.
      run(10, "completed", "2026-11-30T20:00:00Z", "2026-12-01T01:10:00Z"),
      run(11, "completed", "2026-12-01T01:10:00Z", "2026-12-01T06:20:00Z"),
      // 1 Dec's last run, which asks as it ends.
      run(12, "in_progress", "2026-12-01T22:00:00Z", "2026-12-02T05:00:00Z"),
      // Today's: never closed.
      run(13, "queued", "2026-12-02T05:59:00Z", "2026-12-02T05:59:00Z"),
    ];
    const filed = { status: "completed", conclusion: "success", created_at: "2026-12-01T02:00:00.000Z" };
    // Run 12 ends: 1 Dec has closed and nothing has filed it since, 30 Nov was filed after it closed.
    expect(due(runs, [filed], "2026-12-02T06:00:00Z", 12)).toEqual(["due 2026-12-01"]);
    // Asked by another run while run 12 still plays: 1 Dec is not over.
    expect(due(runs, [filed], "2026-12-02T06:00:00Z", 99)).toEqual([]);
    // A filing that failed after 30 Nov closed: no new one is started, but 6 hours on a person hears of it.
    const first = runs.slice(0, 2).map((r, i) => (i === 1 ? { ...r, status: "in_progress" } : r));
    const failed = { ...filed, conclusion: "failure" };
    expect(due(first, [failed], "2026-12-01T06:00:00Z", 11)).toEqual([]);
    expect(due(first, [failed], "2026-12-01T08:00:00Z", 11)).toEqual(["overdue 2026-11-30 6"]);
    // No filing at all: started, and late too.
    expect(due(first, [], "2026-12-01T08:00:00Z", 11)).toEqual(["due 2026-11-30", "overdue 2026-11-30 6"]);
  });

  it("R5664000 gather-alert.sh opens one human issue by its exact title, and comments on it while it is open", () => {
    const dir = mkdtempSync(join(tmpdir(), "gather-alert-"));
    // A stand-in for gh: it keeps each call, keeps the body it was handed and answers the open issue's number.
    writeFileSync(
      join(dir, "gh"),
      `#!/bin/sh\necho "$1 $2" >> "${dir}/calls"\ncase "$1 $2" in\n"issue list") echo "$OPEN" ;;\n*) while [ $# -gt 0 ]; do [ "$1" = --body-file ] && cp "$2" "${dir}/body"; [ "$1" = --title ] && echo "$2" >> "${dir}/calls"; [ "$1" = --label ] && echo "label $2" >> "${dir}/calls"; shift; done; echo "https://example/1" ;;\nesac\n`,
    );
    chmodSync(join(dir, "gh"), 0o755);
    writeFileSync(join(dir, "failed.md"), '- gather day 2026-11-30 was not filed: relation "public.card_tallies" does not exist\n');
    const alert = (open: string): string[] => {
      writeFileSync(join(dir, "calls"), "");
      execFileSync("sh", [GATHER_ALERT, "Gather: a day of gather games was not filed", join(dir, "failed.md")], {
        env: { ...process.env, PATH: `${dir}:${process.env.PATH ?? ""}`, REPO: "o/r", OPEN: open },
      });
      return readFileSync(join(dir, "calls"), "utf8").trim().split("\n");
    };
    expect(alert("")).toEqual(["issue list", "issue create", "Gather: a day of gather games was not filed", "label human"]);
    expect(alert("42")).toEqual(["issue list", "issue comment"]);
    // A schema behind main is named as the cause.
    expect(readFileSync(join(dir, "body"), "utf8")).toMatch(/schema is behind `main`/u);
  });

  it("R5664000 file-staging.sh files a run's files into staging alone, a file at a time and claimed by their contents", () => {
    const dir = mkdtempSync(join(tmpdir(), "file-staging-"));
    const server = join(dir, "server");
    writeFileSync(server, `#!/bin/sh\necho "$DATABASE_URL $1 $2 $(basename "$3")" >> "${dir}/calls"\n`);
    chmodSync(server, 0o755);
    const run = join(dir, "run");
    mkdirSync(join(run, "gather-161-1"), { recursive: true });
    mkdirSync(join(run, "gather-161-2"), { recursive: true });
    writeFileSync(join(run, "gather-161-2", "b.jsonl"), "{}\n");
    writeFileSync(join(run, "gather-161-1", "a.jsonl"), "{}\n");
    writeFileSync(join(run, "gather-161-1", "empty.jsonl"), "");
    execFileSync("sh", [FILING_STAGING, server, run], {
      env: { ...process.env, STATS_IMPORT_DATABASE_URL: "staging", PRODUCTION_STATS_IMPORT_DATABASE_URL: "production" },
    });
    expect(readFileSync(join(dir, "calls"), "utf8").trim().split("\n")).toEqual([
      "staging stats-import --totals-only a.jsonl",
      "staging stats-import --totals-only b.jsonl",
    ]);
  });

  it("R5664000 the lane starts the filing as a day closes and sends its failures to a person, from the jobs that alone may open issues", () => {
    const gather = workflowText("gather.yml");
    const daily = workflowText("gather-production.yml");
    expect(gather).toMatch(/\bsh training\/gather-due\.sh "\$RUNNER_TEMP\/runs\.json" "\$RUNNER_TEMP\/filings\.json" /u);
    expect(gather).toContain('gh workflow run gather-production.yml -R "$REPO" --ref main -f after="$RUN_ID"');
    // The filing waits for the run that started it, and keeps its schedule as a fallback.
    expect(daily).toContain("if: ${{ inputs.staging_run == '' && inputs.after != '' }}");
    expect([...daily.matchAll(/^ {4}- cron: /gmu)]).toHaveLength(1);
    // A failed part, a late day and a failed filing each reach the alert.
    expect(gather).toContain('sh training/gather-alert.sh "$GATHER_FAILED_TITLE"');
    expect(gather).toContain('sh training/gather-alert.sh "$GATHER_UNFILED_TITLE"');
    expect(daily).toContain('sh training/gather-alert.sh "$GATHER_UNFILED_TITLE"');
    expect(gather).toContain("if: ${{ failure() }}");
    expect(daily).toContain("if: ${{ failure() }}");
    // One title for an unfiled day, whichever workflow sees it.
    const title = (text: string): string | undefined => /^ {2}GATHER_UNFILED_TITLE: "([^"]+)"$/mu.exec(text)?.[1];
    expect(title(gather)).toBeDefined();
    expect(title(gather)).toBe(title(daily));
    // Only the jobs that open an issue may.
    expect([...gather.matchAll(/^ {6}issues: write$/gmu)]).toHaveLength(2);
    expect([...daily.matchAll(/^ {6}issues: write$/gmu)]).toHaveLength(1);
    expect(gather).not.toMatch(/^ {2}issues: write$/mu);
    expect(daily).not.toMatch(/^ {2}issues: write$/mu);
    // Run 161's files go into staging alone, a file at a time.
    expect(daily).toMatch(/\bsh training\/file-staging\.sh target\/release\/jackioh-server "\$RUNNER_TEMP\/staging-run"/u);
  });

  it("R5363000 amends R5274000: a file's size no longer sets how many times the totals are rewritten", () => {
    // The lane still writes GATHER_FILE_GAMES games to a file (a game the deadline cuts short holds back
    // only its file's), but the files are filed once a day, so the databases' write load follows the days.
    expect(/^ +GATHER_FILE_GAMES: "(\d+)"$/mu.exec(workflowText("gather.yml"))?.[1]).toBeDefined();
    expect(workflowText("gather.yml")).not.toMatch(/GATHER_POLL_SECONDS/u);
  });
});

describe("R1933000 production's figures are read through STATS_DATABASE_URL, which no workflow imports through", () => {
  it("is read by the win-rate refresh and the size check alone, neither of which imports", () => {
    const readers = workflowFiles.filter((file) => /\bSTATS_DATABASE_URL\b/u.test(workflowText(file)));
    expect(readers.sort()).toEqual(["db-size.yml", "winrates-refresh.yml"]);
    for (const file of readers) expect(workflowText(file), file).not.toContain("stats-import");
  });
});

describe("the staging build", () => {
  it("sets every key the production file sets, so none of production's values reaches staging", () => {
    const staging = new Set(entries(".env.staging").map(([key]) => key));
    for (const [key] of entries(".env.production")) expect(staging.has(key), key).toBe(true);
  });
});

describe("the builds' modes", () => {
  const scripts = (JSON.parse(readFileSync(join(WEB, "package.json"), "utf8")) as { scripts: Record<string, string> }).scripts;

  it("keep both deployed builds in production mode: staging's puts .env.staging in the environment, where Vite never overwrites a variable", () => {
    expect(scripts["build"]).toBe("vite build");
    expect(scripts["build:staging"]).toBe("node --env-file=.env.staging node_modules/vite/bin/vite.js build");
    // The module a player loads, the same for both.
    expect(scripts["prebuild:staging"]).toBe(scripts["prebuild"]);
  });

  it("keep both files out of every other mode: the e2e build and the dev server never read them", () => {
    expect(scripts["build:e2e"]).toBe("vite build --mode development");
    expect(scripts["dev"]).toBe("vite");
  });
});
