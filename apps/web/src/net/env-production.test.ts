// .env.production and .env.staging ship to every browser: only public variables, and hosts the CSP allows.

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
  // R9324005: empty until the site moves; the key is made for browsers.
  "VITE_AMPLIFY_BACKEND_URL",
  "VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY",
  // R10222005: public addresses.
  "VITE_JLORE_LOGIN_URL",
  "VITE_JLORE_ID_DOMAIN",
  "VITE_SERVER_HTTP_URL",
  "VITE_SERVER_WS_URL",
  "VITE_SITE_ORIGIN",
  "VITE_CATALOG_VERSION",
  // R666: provider names only; set once a provider is set up in the Supabase dashboard.
  "VITE_AUTH_OAUTH_PROVIDERS",
  // R2983000: public; never its secret.
  "VITE_GOOGLE_CLIENT_ID",
];

/** What a secret looks like. */
const SECRET = /sb_secret_|service_role|postgres(ql)?:\/\/|-----BEGIN|GOCSPX-/u;

/** Each build: its file, origin, Supabase project (one each, docs/deploy-cloudflare.md 8) and wrangler env. */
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
      // PUBLIC_ENV_VARS agrees.
      const server = readFileSync(join(ROOT, "crates/server/src/env.rs"), "utf8");
      for (const [key] of entries(file)) expect(server, key).toContain(`"${key}"`);
    });

    it("names its own site, its server on the site's own origin, and the Supabase project", () => {
      const values = Object.fromEntries(entries(file));
      expect(values["VITE_SITE_ORIGIN"]).toBe(site);
      // wrangler.jsonc routes /api/* and /ws/* on the site's own address.
      expect(values["VITE_SERVER_HTTP_URL"]).toBe(site);
      expect(values["VITE_SERVER_WS_URL"]).toBe(`wss://${new URL(site).host}/ws/match`);
      expect(values["VITE_SUPABASE_URL"]).toBe(supabase);
      // The publishable key is made for browsers.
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

describe("the builds' Amplify backends", () => {
  it("R9324005 a build signs in with Amplify only in the change that moves its server's sign-in there too, on one backend", () => {
    for (const { file, env } of BUILDS) {
      const values = Object.fromEntries(entries(file));
      const vars = (env === null ? wrangler : wrangler.env?.[env])?.vars ?? {};
      const url = values["VITE_AMPLIFY_BACKEND_URL"];
      const key = values["VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY"];
      expect([url, key], `${file} names both, empty or not`).not.toContain(undefined);
      const moved = vars["DATABASE_KIND"] === "amplify";
      expect(url, file).toBe(moved ? vars["AMPLIFY_BACKEND_URL"] : "");
      expect(key, file).toBe(moved ? vars["AMPLIFY_BACKEND_PUBLISHABLE_KEY"] : "");
    }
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
/** training/file-production.sh (R5335000), kept for runs from before R5363000. */
const FILING_PRODUCTION = join(ROOT, "training/file-production.sh");
/** training/file-staging.sh: pre-R5363000 runs into staging (R5664000). */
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
/** By bare name: a full path would read to ci-scope.test.ts as a file opened here. */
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
    // The filing finds the runs by this marker.
    expect(gather).toMatch(/uses: actions\/upload-artifact@v\d+$/mu);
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
    // Each database is filed by its own site's build and scripts (#6017).
    expect(daily).toContain('sh "$RUNNER_TEMP/$site/training/file-day.sh" "$RUNNER_TEMP/$site-server" "$day" ');
    // Pre-R5363000 runs filed into staging as they played (R5335000).
    expect(daily).toContain('git show "$sha:.github/workflows/gather.yml"');
    expect(daily).toContain("grep -q PRODUCTION_STATS_IMPORT_DATABASE_URL");
    expect(daily).toContain('sh "$RUNNER_TEMP/production/training/file-production.sh" "$RUNNER_TEMP/production-server" "$id" "$dir"');
    const script = readFileSync(FILING_DAY, "utf8");
    expect(script).toContain("PRODUCTION_STATS_IMPORT_DATABASE_URL:-");
    expect(script).toMatch(/DATABASE_URL=\$3 "\$server" stats-import --totals-only --batch-name "gather-day:\$day:\$patch" \$\{5:\+"\$5"\} "\$1"/u);
    // R8150002: a site whose statistics files are begun takes the day into them, with the same batch and flag.
    expect(script).toMatch(/"\$server" stats-fold --dir "\$4" --batch-name "gather-day:\$day:\$patch" \$\{5:\+"\$5"\} "\$1"/u);
  });

  it("R5363000 R6008000 file-day.sh folds a day's records once a version in each database that has an address, staging's newest major alone", () => {
    const dir = mkdtempSync(join(tmpdir(), "file-day-"));
    // A jackioh-server stand-in recording each call.
    const server = join(dir, "server");
    writeFileSync(server, `#!/bin/sh\nfor last; do :; done\necho "$DATABASE_URL $(echo "$@" | grep -o -- "--newest-major-only")" | sed "s/ $//" >> "${dir}/flags"\necho "$DATABASE_URL $1 $2 $3 $4 $(wc -l < "$last")" >> "${dir}/calls"\n`);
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
    expect(readFileSync(join(dir, "flags"), "utf8").trim().split("\n")).toEqual(["staging --newest-major-only", "production", "staging --newest-major-only", "production"]);
    expect(readFileSync(join(dir, "calls"), "utf8").trim().split("\n")).toEqual([
      "staging stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.1 3",
      "production stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.1 3",
      "staging stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.2 2",
      "production stats-import --totals-only --batch-name gather-day:2026-11-29:0.9.2 2",
    ]);
  });

  it("R8150004 file-day.sh folds a day into a site's begun statistics files and leaves that database alone; files with no index pass to the database", () => {
    const dir = mkdtempSync(join(tmpdir(), "file-day-files-"));
    // A jackioh-server stand-in recording each call: the command, then the directory or the database.
    const server = join(dir, "server");
    writeFileSync(server, `#!/bin/sh\nfor last; do :; done\nif [ "$1" = stats-fold ]; then where=$3; else where=$DATABASE_URL; fi\necho "$1 $where $(echo "$@" | grep -o -- "gather-day:[^ ]*") $(echo "$@" | grep -o -- "--newest-major-only") $(wc -l < "$last")" | tr -s " " >> "${dir}/calls"\n`);
    chmodSync(server, 0o755);
    const parts = join(dir, "day");
    mkdirSync(join(parts, "100"), { recursive: true });
    writeFileSync(join(parts, "100", "a.jsonl"), `${[1, 2].map((n) => JSON.stringify({ id: `dev:0.9.1:gather:${n}`, patch: "0.9.1" })).join("\n")}\n`);
    const begun = join(dir, "production-stats");
    mkdirSync(begun);
    writeFileSync(join(begun, "index.json"), "{}");
    const unbegun = join(dir, "staging-stats");
    mkdirSync(unbegun);
    execFileSync("sh", [FILING_DAY, server, "2026-12-17", parts], {
      env: {
        ...process.env,
        STATS_IMPORT_DATABASE_URL: "staging",
        PRODUCTION_STATS_IMPORT_DATABASE_URL: "production",
        STATS_DIR: unbegun,
        PRODUCTION_STATS_DIR: begun,
      },
    });
    expect(readFileSync(join(dir, "calls"), "utf8").trim().split("\n")).toEqual([
      "stats-import staging gather-day:2026-12-17:0.9.1 --newest-major-only 2",
      `stats-fold ${begun} gather-day:2026-12-17:0.9.1 2`,
    ]);
  });

  it("R8150004 the filing keeps each site's files on _stats-<site>, written back by a job that builds nothing, and each deploy serves its site's", () => {
    const daily = workflowText("gather-production.yml");
    expect(daily).toContain('git fetch -q --depth 1 origin "_stats-$site"');
    expect(daily).toContain("STATS_DIR=$staging_files PRODUCTION_STATS_DIR=$production_files");
    expect(daily).toContain('stats-seed --dir "$RUNNER_TEMP/$SITE-stats"');
    expect(daily).toContain('"HEAD:refs/heads/_stats-$site"');
    // The write-back looks for each site's files where it downloads them, by name (#8382): a pattern that
    // matches one artifact unpacks it into the path itself.
    expect(daily).not.toContain("pattern: stats-*");
    expect(daily).toContain("work=$RUNNER_TEMP/stats/stats-$site");
    // The win-rate refresh reads production's development games as production's server does.
    expect(workflowText("winrates-refresh.yml")).toContain("DEV_TOTALS_URL: https://jackioh.com/stats/dev/");
    for (const site of ["staging", "production"]) {
      expect(daily).toContain(`name: stats-${site}\n          path: \${{ runner.temp }}/stats/stats-${site}\n`);
    }
    for (const [file, site] of [["deploy-staging.yml", "staging"], ["promote-production.yml", "production"]] as const) {
      const deploy = workflowText(file);
      expect(deploy, file).toContain(`git fetch -q --depth 1 origin _stats-${site}`);
      expect(deploy, file).toContain('echo "DEV_TOTALS_URL=$SITE/stats/dev/" >> "$GITHUB_ENV"');
      expect(deploy, file).toContain('cp -R "$RUNNER_TEMP/stats-dev/." apps/web/dist/stats/dev/');
      // The deploy and its rollback alike name the files to the server.
      expect(deploy.split('${DEV_TOTALS_URL:+--var "DEV_TOTALS_URL:$DEV_TOTALS_URL"}').length - 1, file).toBe(2);
    }
  });

  it("R8150006 staging's statistics files answer with no sign-in, and each deploy fetches their stamp so before it checks the statistics", () => {
    // Access lets the server's fetch of the files through: an application of their own path whose one
    // policy bypasses it for everyone.
    interface AccessPolicy { id: string; decision: string; include: unknown }
    interface AccessApplication { id: string; domain: string; policies: string[] }
    const { access } = JSON.parse(readFileSync(join(ROOT, "infra/cloudflare.json"), "utf8")) as {
      access: { policies: AccessPolicy[]; applications: AccessApplication[] };
    };
    const files = access.applications.filter((app) => app.domain === "staging.jackioh.com/stats/dev");
    expect(files, "infra/cloudflare.json's application for staging's statistics files").toHaveLength(1);
    expect(files[0]?.policies).toHaveLength(1);
    const policy = access.policies.find((p) => p.id === files[0]?.policies[0]);
    expect(policy?.decision).toBe("bypass");
    expect(policy?.include).toEqual([{ everyone: {} }]);
    // The path the application opens is the one the deploys name to the server.
    expect(workflowText("deploy-staging.yml")).toContain('echo "DEV_TOTALS_URL=$SITE/stats/dev/" >> "$GITHUB_ENV"');
    expect(workflowText("deploy-staging.yml")).toContain("SITE: https://staging.jackioh.com");
    for (const file of ["deploy-staging.yml", "promote-production.yml"]) {
      const deploy = workflowText(file);
      const probe = deploy.indexOf("- name: the statistics files answer without a sign-in");
      expect(probe, file).toBeGreaterThan(deploy.indexOf("- name: deploy the site and its server"));
      expect(probe, file).toBeLessThan(deploy.indexOf("- name: the card statistics load\n"));
      const step = deploy.slice(probe, deploy.indexOf("\n\n", probe));
      expect(step, file).toContain("if: env.DEV_TOTALS_URL != ''");
      expect(step, file).toContain(`curl -sS --max-time 60 "\${DEV_TOTALS_URL}stamp.json" | jq -e '.generation | numbers'`);
      // As the server asks: no Access token and no redirect followed.
      expect(step, file).not.toMatch(/CF_ACCESS|cf-access|-L\b|--location/iu);
    }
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
    // A failed filing: none restarted, but 6 hours on a person hears of it.
    const first = runs.slice(0, 2).map((r, i) => (i === 1 ? { ...r, status: "in_progress" } : r));
    const failed = { ...filed, conclusion: "failure" };
    expect(due(first, [failed], "2026-12-01T06:00:00Z", 11)).toEqual([]);
    expect(due(first, [failed], "2026-12-01T08:00:00Z", 11)).toEqual(["overdue 2026-11-30 6"]);
    // No filing at all: started, and late too.
    expect(due(first, [], "2026-12-01T08:00:00Z", 11)).toEqual(["due 2026-11-30", "overdue 2026-11-30 6"]);
  });

  it("R5664000 gather-alert.sh opens one human issue by its exact title, and comments on it while it is open", () => {
    const dir = mkdtempSync(join(tmpdir(), "gather-alert-"));
    // A gh stand-in.
    writeFileSync(
      join(dir, "gh"),
      `#!/bin/sh\necho "$1 $2" >> "${dir}/calls"\ncase "$1 $2" in\n"issue list") echo "$OPEN" ;;\n*) while [ $# -gt 0 ]; do [ "$1" = --body-file ] && cp "$2" "${dir}/body"; [ "$1" = --title ] && echo "$2" >> "${dir}/calls"; [ "$1" = --label ] && echo "label $2" >> "${dir}/calls"; [ "$1" = --add-assignee ] && echo "assignee $2" >> "${dir}/calls"; shift; done; echo "https://example/1" ;;\nesac\n`,
    );
    chmodSync(join(dir, "gh"), 0o755);
    writeFileSync(join(dir, "failed.md"), '- gather day 2026-11-30 was not filed: relation "public.card_tallies" does not exist\n');
    const alert = (open: string, assignees = ""): string[] => {
      writeFileSync(join(dir, "calls"), "");
      execFileSync("sh", [GATHER_ALERT, "Gather: a day of gather games was not filed", join(dir, "failed.md")], {
        env: { ...process.env, PATH: `${dir}:${process.env.PATH ?? ""}`, REPO: "o/r", OPEN: open, ASSIGNEES: assignees },
        stdio: ["ignore", "pipe", "ignore"],
      });
      return readFileSync(join(dir, "calls"), "utf8").trim().split("\n");
    };
    const opened = ["issue list", "issue create", "Gather: a day of gather games was not filed", "label human"];
    expect(alert("")).toEqual(opened);
    expect(alert("42")).toEqual(["issue list", "issue comment"]);
    // #6078: the issue names the people HUMAN_ALERT_ASSIGNEES lists as it opens, one login a call.
    expect(alert("", "ann,bo")).toEqual([...opened, "issue edit", "assignee ann", "issue edit", "assignee bo"]);
    expect(alert("42", "ann,bo")).toEqual(["issue list", "issue comment"]);
    // A schema behind its own site's branch is named as the cause (#6017).
    expect(readFileSync(join(dir, "body"), "utf8")).toMatch(/schema is behind its own site's branch/u);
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
    // The alert job, under the owner's guard as every job of the lane is (#6036).
    expect(gather).toContain("if: ${{ vars.RELEASE_LINE_OWNER == 'true' && (failure()) }}");
    expect(daily).toContain("if: ${{ failure() }}");
    // One title for an unfiled day, whichever workflow sees it.
    const title = (text: string): string | undefined => /^ {2}GATHER_UNFILED_TITLE: "([^"]+)"$/mu.exec(text)?.[1];
    expect(title(gather)).toBeDefined();
    expect(title(gather)).toBe(title(daily));
    // Only the jobs that open an issue may.
    expect([...gather.matchAll(/^ {6}issues: write$/gmu)]).toHaveLength(2);
    // The filing, its ledger job when the ledger could not be written (R6020000), and its statistics files'
    // job when the files could not be written back (R8150004).
    expect([...daily.matchAll(/^ {6}issues: write$/gmu)]).toHaveLength(3);
    expect(daily).toContain('sh training/gather-alert.sh "$GATHER_STATS_TITLE"');
    expect(gather).not.toMatch(/^ {2}issues: write$/mu);
    expect(daily).not.toMatch(/^ {2}issues: write$/mu);
    // Run 161's files go into staging alone, a file at a time.
    expect(daily).toContain('sh "$RUNNER_TEMP/staging/training/file-staging.sh" "$RUNNER_TEMP/staging-server" "$RUNNER_TEMP/staging-run"');
  });

  it("R6019000 a gather file holds 50 games, and each part counts what it played, kept and lost to its deadline", () => {
    const gather = workflowText("gather.yml");
    expect(/^ {2}GATHER_FILE_GAMES: "(\d+)"$/mu.exec(gather)?.[1]).toBe("50");
    // The tool lists each game as it finishes, so the count survives `timeout`.
    expect(gather).toContain('--played "$RUNNER_TEMP/played"');
    // The count runs whatever stopped the part, and a finished game in no file is a discarded one.
    expect(gather).toMatch(/- name: count the part's games\n {8}id: count\n {8}if: \$\{\{ always\(\) && steps\.play\.outputs\.dir != '' \}\}/u);
    expect(gather).toContain("discarded=$(( played - unrecorded - kept ))");
    expect(gather).toContain("$played games played: $kept kept in $files files, $discarded discarded at the deadline ($percent%)");
    // Seven parts: the owner's call on #9468 (five before, #6019 step 4).
    expect(gather).toContain("part: [1, 2, 3, 4, 5, 6, 7]\n");
  });

  it("R6019001 at its deadline a gather part starts no new file and plays out the ones it began, under the job's limit", () => {
    const gather = workflowText("gather.yml");
    // The tool is told the deadline; `timeout` is only the hard stop, the grace after it.
    expect(gather).toContain('--stop-at "$deadline"');
    expect(gather).toContain('timeout "$(( deadline - $(date +%s) + GATHER_STOP_GRACE_MINUTES * 60 ))"');
    const number = (name: string) => Number(new RegExp(`^ {2}${name}: "(\\d+)"$`, "mu").exec(gather)?.[1]);
    const hours = number("GATHER_HOURS");
    const grace = number("GATHER_STOP_GRACE_MINUTES");
    expect(grace).toBeGreaterThan(0);
    // The job's own limit (the gather job's timeout-minutes) keeps room for the build and the uploads.
    const limit = Number(/name: gather the newest patch[^\n]*\n(?:.*\n)*? {4}timeout-minutes: (\d+)/u.exec(gather)?.[1]);
    const buildAndUploadMinutes = 15;
    expect(hours * 60 + grace + buildAndUploadMinutes).toBeLessThanOrEqual(limit);
  });

  it("R6020000 every part and every folded batch is a line of the ledger, written by the one job that may, and a day with a part missing is not filed", () => {
    const gather = workflowText("gather.yml");
    const daily = workflowText("gather-production.yml");
    const job = (text: string, name: string): string => (text.split(`\n  ${name}:\n`)[1] ?? "").split(/^ {2}[a-z]+:\n/mu)[0] ?? "";
    // The parts hold `contents: read` and leave their figures; one job after them writes the ledger.
    expect(gather).toMatch(/^permissions:\n {2}contents: read$/mu);
    expect(job(gather, "gather")).toContain("name: figures-${{ github.run_number }}-${{ matrix.part }}");
    expect(job(gather, "gather")).not.toContain("pipeline_data.py");
    expect(job(gather, "ledger")).toContain("      contents: write\n");
    expect(job(gather, "ledger")).toContain('python3 .github/ci/pipeline_data.py lines "gather/${day:0:7}.jsonl"');
    // The filing reads the ledger, checks each day against it before any site is filed, and reads no database for it.
    const filing = job(daily, "file");
    expect(filing).not.toContain("contents: write");
    expect(filing.indexOf("gather_ledger.py missing")).toBeGreaterThan(0);
    expect(filing.indexOf("gather_ledger.py missing")).toBeLessThan(filing.indexOf('sh "$RUNNER_TEMP/$site/training/file-day.sh"'));
    expect(filing).toContain('python3 .github/ci/gather_ledger.py filed "$GITHUB_RUN_ID" <<< "$out"');
    // Its batches reach the data branch through a job that runs main's script and no site's build.
    const ledger = job(daily, "ledger");
    expect(ledger).toContain("      contents: write\n");
    expect(ledger).toContain("LINES: ${{ needs.file.outputs.lines }}");
    expect(ledger).not.toMatch(/cargo|file-day\.sh|DATABASE_URL/u);
    for (const script of [".github/ci/gather_ledger.py", ".github/ci/pipeline_data.py"]) {
      expect(readFileSync(join(ROOT, script), "utf8"), script).not.toMatch(/psql|DATABASE_URL/u);
    }

    // What file-day.sh prints is what the ledger's line is made of, and a day filed before adds none.
    const dir = mkdtempSync(join(tmpdir(), "gather-ledger-"));
    const server = join(dir, "server");
    writeFileSync(
      server,
      `#!/bin/sh\nif [ -n "\${AGAIN:-}" ]; then echo "stats:import: read 3 records; this file (batch abc) was imported before, so nothing was folded"\nelse echo "stats:import: read 3 records, folded 2 into the totals, left out 1 already imported (batch abc)"; fi\n`,
    );
    chmodSync(server, 0o755);
    const run = join(dir, "day", "900", "gather-41-2");
    mkdirSync(run, { recursive: true });
    const record = (n: number): string => JSON.stringify({ id: `dev:0.9.1:gather:${n}`, patch: "0.9.1" });
    writeFileSync(join(run, "a.jsonl"), `${[record(1), record(2), record(3)].join("\n")}\n`);
    const ledgerScript = join(ROOT, ".github/ci/gather_ledger.py");
    const filed = (again: string): object[] => {
      const out = execFileSync("sh", [FILING_DAY, server, "2026-12-08", join(dir, "day")], {
        encoding: "utf8",
        env: { ...process.env, STATS_IMPORT_DATABASE_URL: "staging", PRODUCTION_STATS_IMPORT_DATABASE_URL: "", AGAIN: again },
      });
      const lines = execFileSync("python3", [ledgerScript, "filed", "77"], { encoding: "utf8", input: out });
      return lines.split("\n").filter(Boolean).map((line) => JSON.parse(line) as object);
    };
    expect(filed("")).toEqual([
      { kind: "filing", day: "2026-12-08", version: "0.9.1", site: "staging", batch: "abc", read: 3, folded: 2, left_out: 1, filing_run: "77" },
    ]);
    expect(filed("1")).toEqual([]);
    // A part the ledger says kept more games than its artifact holds is named: the day, by the caller, and the version and part here.
    const part = { kind: "part", day: "2026-12-08", run: "900", number: 41, attempt: 1, version: "0.9.1", played: 60, discarded: 10, unrecorded: 0 };
    const missing = (lines: object[]): string =>
      execFileSync("python3", [ledgerScript, "missing", "2026-12-08", join(dir, "day")], { encoding: "utf8", input: lines.map((line) => JSON.stringify(line)).join("\n") });
    expect(missing([{ ...part, part: 2, kept: 3 }])).toBe("");
    expect(missing([{ ...part, part: 2, kept: 3 }, { ...part, part: 4, kept: 50 }])).toBe(
      "version 0.9.1, run 41 part 4: the ledger has 50 games kept and its artifact holds 0\n",
    );
  });

  it("R5363000 amends R5274000: a file's size no longer sets how many times the totals are rewritten", () => {
    // Files are filed once a day, so database write load follows the days.
    expect(/^ +GATHER_FILE_GAMES: "(\d+)"$/mu.exec(workflowText("gather.yml"))?.[1]).toBeDefined();
    expect(workflowText("gather.yml")).not.toMatch(/GATHER_POLL_SECONDS/u);
  });
});

describe("R1933000 production's figures are read through STATS_DATABASE_URL, which no workflow imports through", () => {
  it("is read by the size check alone, which imports nothing", () => {
    const readers = workflowFiles.filter((file) => /\bSTATS_DATABASE_URL\b/u.test(workflowText(file)));
    expect(readers.sort()).toEqual(["db-size.yml"]);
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

describe("R6009000 the hosts' alerts follow what is billed", () => {
  const env = (text: string, name: string): string | undefined => new RegExp(`^ {2}${name}: "?([^"\\n]*)"?$`, "mu").exec(text)?.[1];

  it("R6009000 a site's container awake over four hours a day opens its issue, and the dollars are a backstop derived from the container", () => {
    const spend = workflowText("cf-spend.yml");
    expect(env(spend, "AWAKE_ALERT_HOURS")).toBe("4");
    expect(env(spend, "AWAKE_DAYS")).toBe("3");
    // Each site is found by the container application wrangler.jsonc names.
    const containers = (vars: unknown): string[] => ((vars as { containers?: { name: string }[] }).containers ?? []).map(({ name }) => name);
    const sites = (env(spend, "SITE_CONTAINERS") ?? "").split(" ").map((pair) => pair.split("="));
    expect(sites).toEqual([
      ["production", containers(wrangler)[0]],
      ["staging", containers(wrangler.env?.["staging"])[0]],
    ]);
    // No fixed dollar threshold: it is what every site's container costs awake a share of the month.
    expect(spend).not.toMatch(/^ {2}ALERT_DOLLARS:/mu);
    const backstop = (sites.length * Number(env(spend, "CONTAINER_DOLLARS_A_MONTH")) * Number(env(spend, "BACKSTOP_AWAKE_PERCENT"))) / 100;
    expect(backstop).toBe(13.5);
    // The hours alert speaks first: the backstop is more awake hours a day than the alert's.
    expect((24 * Number(env(spend, "BACKSTOP_AWAKE_PERCENT"))) / 100).toBeGreaterThan(Number(env(spend, "AWAKE_ALERT_HOURS")));
    expect(spend).toContain("containersMetricsAdaptiveGroups");
    expect(spend).toContain("python3 .github/ci/pipeline_data.py rows hosts/usage.json");
  });

  it("R5672000 the dollars are the newest billing period's and this project's services' alone, and an ended period's issue gives way", () => {
    const spend = workflowText("cf-spend.yml");
    // bot/tests/test_cf_spend.py runs the step itself against bills of two periods and two projects.
    expect(spend).toContain("(map(.BillingPeriodStart) | max) as $start");
    expect(spend).toContain("map(select(.BillingPeriodStart == $start))");
    // What the two Workers of wrangler.jsonc are billed for; a new kind of binding is a service to add.
    expect(env(spend, "PROJECT_SERVICES")).toBe("Containers|Workers|Durable Objects|Observability");
    const billedElsewhere = ["r2_buckets", "kv_namespaces", "d1_databases", "queues", "ai", "vectorize", "browser", "images", "hyperdrive"];
    for (const site of [wrangler, wrangler.env?.["staging"]]) {
      expect(Object.keys(site ?? {}).filter((key) => billedElsewhere.includes(key))).toEqual([]);
    }
    // It closes what it finds, so it finds only its own.
    expect(spend).toContain('in:title \\"Cloudflare: this billing period\\" author:app/github-actions');
    expect(spend).toContain("The billing period this issue is about has ended.");
  });

  it("R6009000 Supabase's egress and Disk IO are a person's monthly figures, held to 80% of their budgets, and no API or database is read for them", () => {
    const size = workflowText("db-size.yml");
    expect(env(size, "EGRESS_CAP_GB")).toBe("250");
    expect(env(size, "USAGE_ALERT_PERCENT")).toBe("80");
    expect(env(size, "CHECK_EVERY_DAYS")).toBe("31");
    for (const input of ["egress_gb", "production_disk_io", "staging_disk_io"]) {
      expect(size, input).toMatch(new RegExp(`^ {6}${input}:$`, "mu"));
    }
    const usage = size.split("\n  usage:\n")[1] ?? "";
    expect(usage).toContain("python3 .github/ci/pipeline_data.py rows hosts/usage.json");
    expect(usage).toContain("Supabase: the monthly egress and Disk IO check is due");
    expect(usage).not.toMatch(/DATABASE_URL|psql|curl|api\.supabase\.com/u);
    // Neither alert workflow holds a secret that could change a host: reading is all either does.
    expect(databaseSecrets(workflowText("cf-spend.yml"))).toEqual(new Set());
  });
});
