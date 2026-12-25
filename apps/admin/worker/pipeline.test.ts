// @vitest-environment node
// #6028: the pipeline route answers from GitHub's REST API and the data branch with canned answers, reads each part on its
// own, holds its answer ten minutes, and never calls the site's Worker.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ACCESS_CERTS_URL, ACCESS_TEAM, ACCESS_TOKEN_HEADER, forgetAccessCerts } from "./access.ts";
import { UPSTREAM_TIMEOUT_MS } from "./headers.ts";
import worker, { type Env } from "./index.ts";
import {
  ALERT_AUTHOR,
  ALERT_TITLES,
  DATA_BRANCH,
  GITHUB_API,
  GITHUB_RAW,
  GITHUB_REPOSITORY,
  NO_TOKEN_REASON,
  PIPELINE_CACHE_TTL_SECONDS,
  PIPELINE_RETRY_SECONDS,
  SUPER_LINES_SHOWN,
  TOKEN_REFUSED_STEP,
  TOKEN_RUNS_LOOKED_AT,
  TOKEN_STEP,
  forgetPipelineAnswer,
  ledgerMonths,
  pipelineAnswer,
} from "./pipeline.ts";
import { PIPELINE_PATH, forwards } from "./routes.ts";
import type { PipelineResponse } from "../src/types.ts";

const NOW = Date.UTC(2026, 11, 8, 19, 15);
const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const iso = (ms: number): string => new Date(ms).toISOString();
const SECRET = "ghp_canned_secret_value";

const MAIN = "a".repeat(40);
const STAGING = "b".repeat(40);
const PRODUCTION = "c".repeat(40);
const STAGING_DEPLOYED = "d".repeat(40);
const PRODUCTION_DEPLOYED = "e".repeat(40);

const repo = (path: string): string => `${GITHUB_API}/repos/${GITHUB_REPOSITORY}${path}`;
const raw = (path: string): string => `${GITHUB_RAW}/${GITHUB_REPOSITORY}/${DATA_BRANCH}/${path}`;
const head = (sha: string, at: number): unknown => ({ commit: { sha, commit: { committer: { date: iso(at) } } } });
const comparison = (ahead: number, baseAt: number): unknown => ({
  ahead_by: ahead,
  merge_base_commit: { commit: { committer: { date: iso(baseAt) } } },
});
const DEPLOY_STARTED = NOW - 8 * DAY + HOUR;
const chainCommit = (sha: string, at: number, parent: string, second?: { sha: string; at: number }): unknown => ({
  sha,
  commit: { committer: { date: iso(at) } },
  parents: [{ sha: parent }, ...(second === undefined ? [] : [{ sha: second.sha }])],
});
const run = (id: number, conclusion: string | null, at: number): unknown => ({
  id,
  status: conclusion === null ? "in_progress" : "completed",
  conclusion,
  head_sha: MAIN,
  created_at: iso(at),
  html_url: `https://github.com/${GITHUB_REPOSITORY}/actions/runs/${String(id)}`,
});
const issue = (number: number, title: string, extra: Record<string, unknown> = {}): unknown => ({
  number,
  title,
  html_url: `https://github.com/${GITHUB_REPOSITORY}/issues/${String(number)}`,
  created_at: iso(NOW - HOUR),
  user: { login: ALERT_AUTHOR, type: "Bot" },
  ...extra,
});

const USAGE = [
  { day: "2026-12-07", site: "production", database_mb: 2857 },
  { day: "2026-12-07", site: "staging", database_mb: 2544 },
  { day: "2026-12-07", site: "production", awake_hours: 3.5 },
  { day: "2026-12-08", site: "production", database_mb: 2860, awake_hours: 4 },
  { day: "2026-12-08", site: "organization", egress_gb: 307 },
  { day: "2026-12-08", site: "account", usage_dollars: 12.5 },
  { day: "2026-12-08" },
  "not a row",
];
const LEDGER = [
  { kind: "part", day: "2026-12-07", version: "0.3.8", run: "7", part: 0, attempt: 1, played: 100, kept: 99 },
  { kind: "part", day: "2026-12-07", version: "0.3.8", run: "7", part: 1, attempt: 1, played: 50 },
  // Part 1 played again: only its last attempt counts.
  { kind: "part", day: "2026-12-07", version: "0.3.8", run: "7", part: 1, attempt: 2, played: 40 },
  // Each day is filed into both sites; the day's filed games are the fewer of the two.
  { kind: "filing", day: "2026-12-07", version: "0.3.8", site: "staging", folded: 140, read: 150 },
  { kind: "filing", day: "2026-12-07", version: "0.3.8", site: "production", folded: 90, read: 150 },
  // A day filed into staging only reads as nothing filed.
  { kind: "part", day: "2026-12-08", version: "0.3.8", run: "8", part: 0, attempt: 1, played: 70 },
  { kind: "filing", day: "2026-12-08", version: "0.3.8", site: "staging", folded: 70, read: 70 },
].map((line) => JSON.stringify(line));

const SUPER_LINES = [
  { date: "2026-12-07", run: 500, commit: "4443938", halves: "report-only", gating: "not run", findings: 2, oldest_days: 3 },
  { date: "2026-12-08", run: 501, commit: "5554049", halves: "gating", gating: "failed", findings: null, oldest_days: null },
  // A re-run of 500 appends its line again: the last one counts.
  { date: "2026-12-08", run: 500, commit: "4443938", halves: "report-only", gating: "not run", findings: 1, oldest_days: 4 },
  { date: "2026-12-08" },
].map((line) => JSON.stringify(line));
const WAITING = {
  at: iso(NOW - 2 * HOUR),
  waiting: [
    { number: 31, title: "CI: production promotion failed", url: `https://github.com/${GITHUB_REPOSITORY}/issues/31`, days: 6, assignees: ["ann"] },
    { number: 35, title: "Gather: a gather run failed", url: `https://github.com/${GITHUB_REPOSITORY}/issues/35`, days: 0, assignees: [] },
    { title: "no number" },
  ],
};

/** A completed spec-fold run and the steps of its one job, as the jobs API answers them. */
const foldRun = (id: number, at: number): unknown => ({ id, updated_at: iso(at), html_url: `https://github.com/${GITHUB_REPOSITORY}/actions/runs/${String(id)}` });
const foldJobs = (check: string | null, refusedStep = "skipped", at = NOW - 2 * HOUR): unknown => ({
  jobs: [
    {
      name: "fold the pending paragraphs",
      steps: [
        { name: "Run actions/checkout@v7", status: "completed", conclusion: "success" },
        ...(check === null ? [] : [{ name: TOKEN_STEP, status: "completed", conclusion: check, completed_at: iso(at) }]),
        { name: TOKEN_REFUSED_STEP, status: "completed", conclusion: refusedStep },
      ],
    },
  ],
});
const FOLD_RUNS = repo(`/actions/workflows/spec-fold.yml/runs?branch=main&status=completed&per_page=${String(TOKEN_RUNS_LOOKED_AT)}`);
const foldRunJobs = (id: number): string => repo(`/actions/runs/${String(id)}/jobs?filter=latest&per_page=100`);

type Routes = Map<string, { status?: number; body: unknown }>;

/** Every GitHub answer the route reads, keyed by the URL it is asked at. */
function canned(): Routes {
  const routes: Routes = new Map();
  const set = (url: string, body: unknown, status = 200): void => {
    routes.set(url, { status, body });
  };
  set(repo("/branches/main"), head(MAIN, NOW - HOUR));
  set(repo("/branches/_staging"), head(STAGING, NOW - 3 * HOUR));
  set(repo("/branches/_production"), head(PRODUCTION, NOW - 8 * DAY));
  set(repo("/compare/_staging...main?per_page=1"), comparison(2, NOW - 3 * HOUR));
  set(repo("/compare/_production...main?per_page=1"), comparison(0, 0));
  set(repo("/compare/_production..._staging?per_page=1"), comparison(167, NOW - 8 * DAY - 3 * HOUR));
  set(repo("/deployments?environment=staging&per_page=5"), [
    { id: 11, sha: "f".repeat(40) },
    { id: 10, sha: STAGING_DEPLOYED },
  ]);
  set(repo("/deployments/11/statuses?per_page=1"), [{ state: "failure", created_at: iso(NOW - 2 * HOUR) }]);
  set(repo("/deployments/10/statuses?per_page=1"), [{ state: "success", created_at: iso(NOW - 5 * HOUR) }]);
  set(repo("/actions/workflows/promote-production.yml/runs?status=success&per_page=100&page=1"), {
    workflow_runs: [
      { id: 900, updated_at: iso(NOW - DAY) },
      { id: 901, updated_at: iso(NOW - 8 * DAY) },
    ],
  });
  set(repo("/actions/runs/900/jobs?filter=latest&per_page=100"), {
    jobs: [{ name: "build and deploy to Cloudflare", conclusion: "skipped" }],
  });
  set(repo("/actions/runs/901/jobs?filter=latest&per_page=100"), {
    jobs: [{ name: "build and deploy to Cloudflare", conclusion: "success", started_at: iso(DEPLOY_STARTED) }],
  });
  // _production's first-parent chain: its head is newer than the deploy job's start, its parent is the deployed commit.
  set(repo("/commits/_production"), chainCommit(PRODUCTION, NOW - 7 * DAY, PRODUCTION_DEPLOYED));
  set(repo(`/commits/${PRODUCTION_DEPLOYED}`), chainCommit(PRODUCTION_DEPLOYED, NOW - 8 * DAY - HOUR, "9".repeat(40)));
  set(repo("/actions/workflows/super.yml/runs?branch=main&event=schedule&per_page=5"), {
    workflow_runs: [run(3, "success", NOW - 12 * HOUR), run(2, "success", NOW - 36 * HOUR)],
  });
  set(repo("/actions/workflows/super.yml/runs?branch=_staging&event=workflow_dispatch&per_page=5"), {
    workflow_runs: [run(7, "failure", NOW - 12 * HOUR), run(6, null, NOW - HOUR), run(5, "success", NOW - 2 * DAY)],
  });
  set(repo("/actions/runs/7/jobs?filter=latest&per_page=100"), {
    jobs: [
      { name: "fuzz", status: "completed", conclusion: "success", html_url: "https://github.com/jobs/1" },
      { name: "e2e (full)", status: "completed", conclusion: "failure", html_url: "https://github.com/jobs/2" },
    ],
  });
  set(repo("/issues?state=open&sort=created&direction=desc&per_page=100&page=1"), [
    issue(40, "CI: daily super run failed"),
    issue(41, "Something else entirely"),
    issue(42, "CI: daily super run failed", { pull_request: {} }),
    issue(43, "Gather: a day of gather games was not filed"),
    issue(44, "CI: daily super run failed", { user: { login: "someone-else", type: "User" } }),
    issue(45, "CI: production promotion failed", { user: { login: "github-actions", type: "User" } }),
    issue(46, "CI: staging deploy rolled back", { user: null }),
  ]);
  set(raw("hosts/usage.json"), USAGE);
  set(raw("gather/2026-12.jsonl"), LEDGER.join("\n"));
  set(FOLD_RUNS, { workflow_runs: [foldRun(60, NOW - 2 * HOUR), foldRun(59, NOW - 26 * HOUR)] });
  set(foldRunJobs(60), foldJobs("success"));
  set(foldRunJobs(59), foldJobs("success", "skipped", NOW - 26 * HOUR));
  set(raw("super/2026-12.jsonl"), SUPER_LINES.join("\n"));
  set(raw("waiting.json"), WAITING);
  return routes;
}

type Seen = { url: string; authorization: string | undefined };

/** Installs the fake `fetch`; a URL no route names is a 404, and every request is recorded. */
function install(routes: Routes): Seen[] {
  const seen: Seen[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((url: string, init: RequestInit = {}) => {
      const headers = (init.headers ?? {}) as Record<string, string>;
      seen.push({ url, authorization: headers["authorization"] });
      const route = routes.get(url);
      if (route === undefined) return Promise.resolve(new Response("not found", { status: 404 }));
      const body = typeof route.body === "string" ? route.body : JSON.stringify(route.body);
      return Promise.resolve(new Response(body, { status: route.status ?? 200 }));
    }),
  );
  return seen;
}

function ok<T>(part: { available: boolean } & Record<string, unknown>): T {
  expect(part.available, JSON.stringify(part)).toBe(true);
  return part["value"] as T;
}

beforeEach(() => {
  forgetPipelineAnswer();
});

afterEach(() => {
  forgetAccessCerts();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("#6028 what the pipeline route reads", () => {
  it("answers every part from the canned GitHub and data-branch answers", async () => {
    const seen = install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(answer.generatedAt).toBe(NOW);
    expect(ok(answer.branches)).toEqual([
      { branch: "main", commit: MAIN, committedAt: NOW - HOUR, behind: null, hoursBehind: null },
      { branch: "_staging", commit: STAGING, committedAt: NOW - 3 * HOUR, behind: 2, hoursBehind: 2 },
      { branch: "_production", commit: PRODUCTION, committedAt: NOW - 8 * DAY, behind: 167, hoursBehind: 192 },
    ]);
    expect(ok(answer.stagingDeploy)).toEqual({ commit: STAGING_DEPLOYED, at: NOW - 5 * HOUR });
    expect(ok(answer.productionDeploy)).toEqual({ commit: PRODUCTION_DEPLOYED, at: NOW - 8 * DAY });
    expect(ok(answer.alerts)).toEqual([
      { number: 40, title: "CI: daily super run failed", url: `https://github.com/${GITHUB_REPOSITORY}/issues/40`, createdAt: NOW - HOUR },
      { number: 43, title: "Gather: a day of gather games was not filed", url: `https://github.com/${GITHUB_REPOSITORY}/issues/43`, createdAt: NOW - HOUR },
    ]);
    // Each request carried the token, and the data branch's files were asked for with it too.
    expect(seen.length).toBeGreaterThan(10);
    for (const request of seen) expect(request.authorization).toBe(`Bearer ${SECRET}`);
    expect(JSON.stringify(answer)).not.toContain(SECRET);
  });

  it("keeps the scheduled runs on main and the dispatched runs on _staging apart, with the failed jobs of a failed run", async () => {
    const seen = install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    const main = ok<{ id: number; conclusion: string | null; failedJobs: unknown[] }[]>(answer.mainSuperRuns);
    const staging = ok<{ id: number; status: string; conclusion: string | null; failedJobs: unknown[] }[]>(answer.stagingSuperRuns);
    expect(main.map((entry) => entry.id)).toEqual([3, 2]);
    expect(main.every((entry) => entry.conclusion === "success" && entry.failedJobs.length === 0)).toBe(true);
    expect(staging.map((entry) => [entry.id, entry.status, entry.conclusion])).toEqual([
      [7, "completed", "failure"],
      [6, "in_progress", null],
      [5, "completed", "success"],
    ]);
    expect(staging[0]?.failedJobs).toEqual([{ name: "e2e (full)", url: "https://github.com/jobs/2" }]);
    expect(staging[1]?.failedJobs).toEqual([]);
    const asked = seen.map((request) => request.url);
    expect(asked).toContain(repo("/actions/workflows/super.yml/runs?branch=main&event=schedule&per_page=5"));
    expect(asked).toContain(repo("/actions/workflows/super.yml/runs?branch=_staging&event=workflow_dispatch&per_page=5"));
  });

  it("reads the hosts' figures and the gather lane's day by version", async () => {
    install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    const usage = ok<{ day: string; site: string; databaseMb: number | null; awakeHours: number | null; egressGb: number | null }[]>(answer.usage);
    expect(usage).toHaveLength(6);
    expect(usage[0]).toEqual({ day: "2026-12-07", site: "production", databaseMb: 2857, awakeHours: null, diskIoPercent: null, egressGb: null, usageDollars: null });
    expect(usage.find((row) => row.site === "organization")?.egressGb).toBe(307);
    expect(ok(answer.gather)).toEqual([
      { day: "2026-12-07", version: "0.3.8", played: 140, filed: 90 },
      { day: "2026-12-08", version: "0.3.8", played: 70, filed: 0 },
    ]);
  });

  it("names every alert title once, and compares it whole", () => {
    expect(new Set(ALERT_TITLES).size).toBe(ALERT_TITLES.length);
    expect(ALERT_TITLES).toContain("CI: daily super run failed");
  });

  it("lists only the alerts the workflows' own token opened, whatever else carries an alert's title", async () => {
    install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(ALERT_AUTHOR).toBe("github-actions[bot]");
    const listed = ok<{ number: number }[]>(answer.alerts).map((alert) => alert.number);
    expect(listed).toEqual([40, 43]);
    for (const other of [44, 45, 46]) expect(listed).not.toContain(other);
  });

  it("#8881 lists the alerts of a stopped promotion, release, patch, filing or schedule", async () => {
    // Written out, not read from ALERT_TITLES, so a title taken off the list fails here.
    const titles = [
      "CI: staging promotion failed",
      "CI: GitHub releases failed",
      "CI: a patches promotion or log is stuck",
      "Gather: a filing's statistics files were not written back",
      "CI: a guarded workflow's scheduled run was skipped",
    ];
    const routes = canned();
    routes.set(repo("/issues?state=open&sort=created&direction=desc&per_page=100&page=1"), {
      body: [
        ...titles.map((title, index) => issue(50 + index, title)),
        ...titles.map((title, index) => issue(60 + index, title, { user: { login: "someone-else", type: "User" } })),
      ],
    });
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(ok<{ number: number; title: string }[]>(answer.alerts).map(({ number, title }) => [number, title])).toEqual(
      titles.map((title, index) => [50 + index, title]),
    );
  });

  it("reads the ledger's month and the one before it", () => {
    expect(ledgerMonths(Date.UTC(2026, 11, 8))).toEqual(["2026-11", "2026-12"]);
    expect(ledgerMonths(Date.UTC(2027, 0, 1))).toEqual(["2026-12", "2027-01"]);
  });
});

describe("#6012 the bot's token at its last daily check", () => {
  const RUN = (id: number): string => `https://github.com/${GITHUB_REPOSITORY}/actions/runs/${String(id)}`;

  async function checks(set: (routes: Routes) => void = () => undefined): Promise<unknown> {
    const routes = canned();
    set(routes);
    const seen = install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    expect(seen.map((request) => request.url)).toContain(FOLD_RUNS);
    return ok(answer.botToken);
  }

  it("reads the newest completed run on main whose check passed, and asks for no older run's jobs", async () => {
    const routes = canned();
    const seen = install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    const passed = { accepted: true, at: NOW - 2 * HOUR, url: RUN(60) };
    expect(ok(answer.botToken)).toEqual({ latest: passed, lastAccepted: passed });
    expect(seen.map((request) => request.url)).not.toContain(foldRunJobs(59));
  });

  it("reads a refusal from the check's own failure, and names the last run it passed", async () => {
    expect(await checks((routes) => routes.set(foldRunJobs(60), { body: foldJobs("failure", "failure") }))).toEqual({
      latest: { accepted: false, at: NOW - 2 * HOUR, url: RUN(60) },
      lastAccepted: { accepted: true, at: NOW - 26 * HOUR, url: RUN(59) },
    });
  });

  it("reads a refusal from the step that fails the run, whatever the check step reads", async () => {
    // The check carries continue-on-error, so its own conclusion is not trusted alone.
    const read = (await checks((routes) => routes.set(foldRunJobs(60), { body: foldJobs("success", "failure") }))) as { latest: { accepted: boolean } };
    expect(read.latest.accepted).toBe(false);
  });

  it("passes over a run that never reached the check or skipped it, as no answer either way", async () => {
    for (const jobs of [foldJobs(null), foldJobs("skipped"), foldJobs("cancelled"), { jobs: [] }]) {
      forgetPipelineAnswer();
      expect(await checks((routes) => routes.set(foldRunJobs(60), { body: jobs }))).toEqual({
        latest: { accepted: true, at: NOW - 26 * HOUR, url: RUN(59) },
        lastAccepted: { accepted: true, at: NOW - 26 * HOUR, url: RUN(59) },
      });
    }
  });

  it("answers no check, not a pass, when no run looked at has one, and no last pass when none passed", async () => {
    expect(await checks((routes) => routes.set(FOLD_RUNS, { body: { workflow_runs: [] } }))).toEqual({ latest: null, lastAccepted: null });
    forgetPipelineAnswer();
    expect(
      await checks((routes) => {
        routes.set(foldRunJobs(60), { body: foldJobs("failure") });
        routes.set(foldRunJobs(59), { body: foldJobs("failure", "failure", NOW - 26 * HOUR) });
      }),
    ).toEqual({ latest: { accepted: false, at: NOW - 2 * HOUR, url: RUN(60) }, lastAccepted: null });
  });
});

describe("#6077 #6078 what the data branch says of the super runs and of what waits", () => {
  it("shows each super run's last line, newest run first, and skips a line without its run", async () => {
    install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    expect(ok(answer.superLines)).toEqual([
      { date: "2026-12-08", run: 501, url: `https://github.com/${GITHUB_REPOSITORY}/actions/runs/501`, commit: "5554049", halves: "gating", gating: "failed", findings: null, oldestDays: null },
      { date: "2026-12-08", run: 500, url: `https://github.com/${GITHUB_REPOSITORY}/actions/runs/500`, commit: "4443938", halves: "report-only", gating: "not run", findings: 1, oldestDays: 4 },
    ]);
  });

  it("keeps the newest lines alone, across the month before", async () => {
    const routes = canned();
    const many = Array.from({ length: SUPER_LINES_SHOWN + 5 }, (_, index) => JSON.stringify({ date: "2026-11-30", run: index + 1, gating: "passed" }));
    routes.set(raw("super/2026-11.jsonl"), { body: many.join("\n") });
    install(routes);
    const lines = ok<{ run: number }[]>((await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW)).superLines);
    expect(lines).toHaveLength(SUPER_LINES_SHOWN);
    expect(lines.slice(0, 3).map((line) => line.run)).toEqual([501, 500, SUPER_LINES_SHOWN + 5]);
  });

  it("lists what waits as the daily run wrote it, skipping an entry without its number", async () => {
    install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    expect(ok(answer.waiting)).toEqual({
      at: NOW - 2 * HOUR,
      issues: [
        { number: 31, title: "CI: production promotion failed", url: `https://github.com/${GITHUB_REPOSITORY}/issues/31`, days: 6, assignees: ["ann"] },
        { number: 35, title: "Gather: a gather run failed", url: `https://github.com/${GITHUB_REPOSITORY}/issues/35`, days: 0, assignees: [] },
      ],
    });
  });

  it("says which file the data branch does not have yet, and reads the rest", async () => {
    const routes = canned();
    routes.delete(raw("super/2026-12.jsonl"));
    routes.delete(raw("waiting.json"));
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    expect(answer.superLines).toEqual({ available: false, reason: "the data branch has no super run lines yet" });
    expect(answer.waiting).toEqual({ available: false, reason: "the data branch has no list of what waits yet" });
    expect(answer.usage.available).toBe(true);

    forgetPipelineAnswer();
    routes.set(raw("waiting.json"), { body: "not json" });
    expect((await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW)).waiting).toEqual({ available: false, reason: "the list of what waits is not JSON" });
  });
});

describe("#6028 the ten-minute cache", () => {
  it("issues no request for a second call inside ten minutes, and reads again after", async () => {
    const seen = install(canned());
    const first = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    const requests = seen.length;

    const second = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW + PIPELINE_CACHE_TTL_SECONDS * 1000 - 1);
    expect(second).toBe(first);
    expect(seen).toHaveLength(requests);

    await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW + PIPELINE_CACHE_TTL_SECONDS * 1000);
    expect(seen.length).toBe(requests * 2);
  });

  it("lets calls that arrive together share one read", async () => {
    const seen = install(canned());
    const [a, b] = await Promise.all([pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW), pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW)]);
    expect(a).toBe(b);
    expect(new Set(seen.map((request) => request.url)).size).toBe(seen.length);
  });
});

describe("#9316 a part that failed is asked for again", () => {
  const RETRY = PIPELINE_RETRY_SECONDS * 1000;
  const TTL = PIPELINE_CACHE_TTL_SECONDS * 1000;
  const env = { GITHUB_READ_TOKEN: SECRET };
  const STAGING_RUNS = repo("/actions/workflows/super.yml/runs?branch=_staging&event=workflow_dispatch&per_page=5");
  // What reading the `_staging` runs asks: the list, then the failed run's jobs.
  const STAGING_PART = [STAGING_RUNS, repo("/actions/runs/7/jobs?filter=latest&per_page=100")];

  /** The canned routes with the `_staging` runs refused until `repair`. */
  function broken(): { seen: Seen[]; repair: () => void; since: (from: number) => string[] } {
    const routes = canned();
    const good = routes.get(STAGING_RUNS);
    routes.set(STAGING_RUNS, { status: 502, body: "bad gateway" });
    const seen = install(routes);
    return {
      seen,
      repair: () => {
        if (good !== undefined) routes.set(STAGING_RUNS, good);
      },
      since: (from) => seen.slice(from).map((request) => request.url),
    };
  }

  it("#9316 asks again only for the part that failed once the retry time has passed, and holds what it answers", async () => {
    const { seen, repair, since } = broken();
    const first = await pipelineAnswer(env, NOW);
    expect(first.stagingSuperRuns.available).toBe(false);
    repair();
    const requests = seen.length;

    const second = await pipelineAnswer(env, NOW + RETRY);
    expect(since(requests)).toEqual(STAGING_PART);
    expect(ok<{ id: number }[]>(second.stagingSuperRuns).map((entry) => entry.id)).toEqual([7, 6, 5]);
    expect(second).toEqual({ ...first, stagingSuperRuns: second.stagingSuperRuns });
    expect(second.generatedAt).toBe(NOW);
    // The answer handed out before the retry is left as it was.
    expect(first.stagingSuperRuns.available).toBe(false);

    expect(await pipelineAnswer(env, NOW + TTL - 1)).toBe(second);
    expect(seen).toHaveLength(requests + STAGING_PART.length);
  });

  it("#9316 asks nothing for a failed part inside the retry time", async () => {
    const { seen, since } = broken();
    const first = await pipelineAnswer(env, NOW);
    const requests = seen.length;

    expect(await pipelineAnswer(env, NOW + RETRY - 1)).toBe(first);
    expect(seen).toHaveLength(requests);

    // A retry that fails again counts its own minute from when it started.
    const again = NOW + RETRY + 5000;
    const second = await pipelineAnswer(env, again);
    expect(second.stagingSuperRuns.available).toBe(false);
    expect(since(requests)).toEqual([STAGING_RUNS]);
    expect(await pipelineAnswer(env, again + RETRY - 1)).toBe(second);
    expect(seen).toHaveLength(requests + 1);
    await pipelineAnswer(env, again + RETRY);
    expect(since(requests)).toEqual([STAGING_RUNS, STAGING_RUNS]);
  });

  it("#9316 holds a part that recovered for its own ten minutes", async () => {
    const { seen, repair, since } = broken();
    await pipelineAnswer(env, NOW);
    repair();
    await pipelineAnswer(env, NOW + RETRY);
    let requests = seen.length;

    const later = await pipelineAnswer(env, NOW + TTL);
    expect(since(requests)).toContain(repo("/branches/main"));
    for (const url of STAGING_PART) expect(since(requests)).not.toContain(url);
    // The recovered part is now the oldest one held.
    expect(later.generatedAt).toBe(NOW + RETRY);
    requests = seen.length;

    expect(await pipelineAnswer(env, NOW + RETRY + TTL - 1)).toBe(later);
    expect(seen).toHaveLength(requests);
    const last = await pipelineAnswer(env, NOW + RETRY + TTL);
    expect(since(requests)).toEqual(STAGING_PART);
    expect(last.generatedAt).toBe(NOW + TTL);
  });

  it("#9316 lets two requests at once share one retry", async () => {
    const { seen, repair, since } = broken();
    await pipelineAnswer(env, NOW);
    repair();
    const requests = seen.length;

    const [a, b] = await Promise.all([pipelineAnswer(env, NOW + RETRY), pipelineAnswer(env, NOW + RETRY)]);
    expect(a).toBe(b);
    expect(since(requests)).toEqual(STAGING_PART);
  });

  it("#9316 shares a read still in flight past the retry time", async () => {
    const seen = install(canned());
    const answerGithub = vi.mocked(fetch).getMockImplementation() as (url: string, init?: RequestInit) => Promise<Response>;
    let release = (): void => undefined;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    vi.mocked(fetch).mockImplementation((url, init) => {
      const answered = answerGithub(String(url), init);
      return String(url) === STAGING_RUNS ? gate.then(() => answered) : answered;
    });

    const first = pipelineAnswer(env, NOW);
    const second = pipelineAnswer(env, NOW + RETRY * 2);
    expect(second).toBe(first);
    release();
    expect((await second).stagingSuperRuns.available).toBe(true);
    expect(new Set(seen.map((request) => request.url)).size).toBe(seen.length);
  });

  it("#9316 asks api.github.com nothing on a retry with no token", async () => {
    for (const unset of [{}, { GITHUB_READ_TOKEN: "" }]) {
      forgetPipelineAnswer();
      const seen = install(canned());
      await pipelineAnswer(unset, NOW);
      const requests = seen.length;

      const retried = await pipelineAnswer(unset, NOW + RETRY);
      expect(retried.branches).toEqual({ available: false, reason: NO_TOKEN_REASON });
      expect(seen.some((request) => request.url.startsWith(GITHUB_API))).toBe(false);
      // The data branch's parts were read, so they are kept.
      expect(seen).toHaveLength(requests);
    }
  });
});

describe("#6028 a part that cannot be read", () => {
  it("blanks the GitHub parts alone when GITHUB_READ_TOKEN is unset, and reads the data branch without a token", async () => {
    const seen = install(canned());
    const answer = await pipelineAnswer({}, NOW);

    for (const part of [answer.branches, answer.stagingDeploy, answer.productionDeploy, answer.mainSuperRuns, answer.stagingSuperRuns, answer.alerts, answer.botToken]) {
      expect(part).toEqual({ available: false, reason: NO_TOKEN_REASON });
    }
    for (const part of [answer.usage, answer.gather, answer.superLines, answer.waiting]) expect(part.available).toBe(true);
    expect(seen.every((request) => request.url.startsWith(GITHUB_RAW) && request.authorization === undefined)).toBe(true);
    expect(seen.some((request) => request.url.startsWith(GITHUB_API))).toBe(false);
  });

  it("treats an empty secret as unset", async () => {
    install(canned());
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: "" }, NOW);
    expect(answer.branches).toEqual({ available: false, reason: NO_TOKEN_REASON });
  });

  it("blanks the data parts alone when the data branch has no file, and says which", async () => {
    const routes = canned();
    routes.delete(raw("hosts/usage.json"));
    routes.delete(raw("gather/2026-12.jsonl"));
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(answer.usage).toEqual({ available: false, reason: "the data branch has no usage file yet" });
    expect(answer.gather).toEqual({ available: false, reason: "the data branch has no gather ledger yet" });
    expect(answer.branches.available).toBe(true);
    expect(answer.alerts.available).toBe(true);
    expect(answer.mainSuperRuns.available).toBe(true);
  });

  it("blanks one GitHub part when GitHub refuses it, and no other", async () => {
    const routes = canned();
    routes.set(repo("/actions/workflows/super.yml/runs?branch=_staging&event=workflow_dispatch&per_page=5"), { status: 403, body: "rate limited" });
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(answer.stagingSuperRuns.available).toBe(false);
    expect(answer.stagingSuperRuns).toMatchObject({ reason: expect.stringContaining("403") as unknown as string });
    expect(JSON.stringify(answer.stagingSuperRuns)).not.toContain(SECRET);
    for (const part of [answer.branches, answer.mainSuperRuns, answer.alerts, answer.stagingDeploy, answer.productionDeploy]) {
      expect(part.available).toBe(true);
    }
  });

  it("leaves a branch's distance null when only its comparison cannot be read", async () => {
    const routes = canned();
    routes.delete(repo("/compare/_staging...main?per_page=1"));
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    const rows = ok<{ branch: string; behind: number | null; hoursBehind: number | null }[]>(answer.branches);
    expect(rows[1]).toMatchObject({ branch: "_staging", behind: null, hoursBehind: null });
    expect(rows[2]).toMatchObject({ branch: "_production", behind: 167 });
  });

  it("finds production's deploy past the first page of runs that skipped it", async () => {
    const routes = canned();
    const skipped = Array.from({ length: 100 }, (_, index) => ({ id: 1000 + index, updated_at: iso(NOW - DAY) }));
    for (const entry of skipped) {
      routes.set(repo(`/actions/runs/${String(entry.id)}/jobs?filter=latest&per_page=100`), {
        body: { jobs: [{ name: "build and deploy to Cloudflare", conclusion: "skipped", started_at: iso(DEPLOY_STARTED) }] },
      });
    }
    routes.set(repo("/actions/workflows/promote-production.yml/runs?status=success&per_page=100&page=1"), {
      body: { workflow_runs: skipped },
    });
    routes.set(repo("/actions/workflows/promote-production.yml/runs?status=success&per_page=100&page=2"), {
      body: { workflow_runs: [{ id: 901, updated_at: iso(NOW - 8 * DAY) }] },
    });
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(ok(answer.productionDeploy)).toEqual({ commit: PRODUCTION_DEPLOYED, at: NOW - 8 * DAY });
  });

  it("names production's deployed commit from its first-parent chain, not a later promotion's second parent", async () => {
    const routes = canned();
    const later = "b".repeat(40);
    const brought = "d".repeat(40);
    // A later promotion (after the deploy job started) merged a main commit dated inside the window.
    routes.set(repo("/commits/_production"), {
      body: chainCommit(later, NOW - DAY, PRODUCTION, { sha: brought, at: DEPLOY_STARTED - 1000 }),
    });
    routes.set(repo(`/commits/${PRODUCTION}`), { body: chainCommit(PRODUCTION, NOW - 8 * DAY + HOUR / 2, PRODUCTION_DEPLOYED) });
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(ok<{ commit: string }>(answer.productionDeploy).commit).toBe(PRODUCTION);
  });

  it("shows a run that went red by a job running out of time with that job linked", async () => {
    const routes = canned();
    routes.set(repo("/actions/workflows/super.yml/runs?branch=_staging&event=workflow_dispatch&per_page=5"), {
      body: { workflow_runs: [run(7, "cancelled", NOW - HOUR)] },
    });
    routes.set(repo("/actions/runs/7/jobs?filter=latest&per_page=100"), {
      body: {
        jobs: [
          { name: "fuzz", status: "completed", conclusion: "success", html_url: "https://github.com/jobs/1" },
          { name: "e2e (full)", status: "completed", conclusion: "cancelled", html_url: "https://github.com/jobs/2" },
          { name: "later", status: "completed", conclusion: "skipped", html_url: "https://github.com/jobs/3" },
        ],
      },
    });
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(ok<{ failedJobs: unknown[] }[]>(answer.stagingSuperRuns)[0]?.failedJobs).toEqual([
      { name: "e2e (full)", url: "https://github.com/jobs/2" },
    ]);
  });

  it("answers a deploy nobody made as none, not as an error", async () => {
    const routes = canned();
    routes.set(repo("/deployments?environment=staging&per_page=5"), { body: [] });
    routes.set(repo("/actions/workflows/promote-production.yml/runs?status=success&per_page=100&page=1"), { body: { workflow_runs: [] } });
    install(routes);
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);

    expect(answer.stagingDeploy).toEqual({ available: true, value: null });
    expect(answer.productionDeploy).toEqual({ available: true, value: null });
  });

  it("calls a usage file that is not a list of rows unreadable, and a renamed figure absent", async () => {
    const routes = canned();
    routes.set(raw("hosts/usage.json"), { body: "{}" });
    install(routes);
    expect((await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW)).usage).toEqual({ available: false, reason: "the usage file is not a list of rows" });

    forgetPipelineAnswer();
    routes.set(raw("hosts/usage.json"), { body: [{ day: "2026-12-08", site: "production", db_megabytes: 1 }] });
    const renamed = ok<{ databaseMb: number | null }[]>((await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW)).usage);
    expect(renamed[0]?.databaseMb).toBeNull();
  });

  it("never fails the route when nothing can be reached", async () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
    const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    for (const part of [answer.branches, answer.alerts, answer.usage, answer.gather]) expect(part.available).toBe(false);
  });

  it("#7697 bounds every GitHub and data-branch read with the shared timeout", async () => {
    const timeout = vi.spyOn(AbortSignal, "timeout");
    try {
      const routes = canned();
      const signals: unknown[] = [];
      vi.stubGlobal(
        "fetch",
        vi.fn((url: string, init: RequestInit = {}) => {
          signals.push(init.signal);
          const route = routes.get(url);
          if (route === undefined) return Promise.resolve(new Response("not found", { status: 404 }));
          const body = typeof route.body === "string" ? route.body : JSON.stringify(route.body);
          return Promise.resolve(new Response(body, { status: route.status ?? 200 }));
        }),
      );
      const answer = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
      expect(answer.branches.available).toBe(true);
      expect(signals.length).toBeGreaterThan(10);
      expect(timeout).toHaveBeenCalledTimes(signals.length);
      for (const call of timeout.mock.calls) expect(call).toEqual([UPSTREAM_TIMEOUT_MS]);
      expect(UPSTREAM_TIMEOUT_MS).toBe(10_000);
      for (const signal of signals) expect(signal).toBeInstanceOf(AbortSignal);
    } finally {
      timeout.mockRestore();
    }
  });

  it("#7697 an aborted read answers the same unavailable reasons a refused one does", async () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
    const refused = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    expect(refused.branches.available).toBe(false);

    forgetPipelineAnswer();
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.reject(new DOMException("The operation was aborted.", "TimeoutError"))),
    );
    const aborted = await pipelineAnswer({ GITHUB_READ_TOKEN: SECRET }, NOW);
    expect(aborted).toEqual(refused);
    for (const part of [aborted.branches, aborted.alerts, aborted.usage, aborted.gather]) {
      expect(part.available).toBe(false);
    }
  });
});

describe("#6028 the route in the Worker", () => {
  const AUD = "aud-tag-of-the-dashboard";
  const KID = "key-1";
  const NOW_S = Math.floor(NOW / 1000);
  const RS256 = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" } as const;

  const base64url = (bytes: Uint8Array): string =>
    btoa(String.fromCharCode(...bytes))
      .replace(/\+/gu, "-")
      .replace(/\//gu, "_")
      .replace(/=/gu, "");
  const part = (value: unknown): string => base64url(new TextEncoder().encode(JSON.stringify(value)));

  /** Fetch answers Access's keys and every GitHub request the route makes. */
  async function setup(): Promise<{ token: string; seen: Seen[]; site: ReturnType<typeof vi.fn>; env: Env }> {
    const pair = (await crypto.subtle.generateKey({ ...RS256, modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]) }, true, ["sign", "verify"])) as CryptoKeyPair;
    const jwk = (await crypto.subtle.exportKey("jwk", pair.publicKey)) as JsonWebKey;
    const head64 = part({ alg: "RS256", kid: KID, typ: "JWT" });
    const body64 = part({ iss: ACCESS_TEAM, aud: [AUD], exp: NOW_S + 60, nbf: NOW_S - 60 });
    const signature = await crypto.subtle.sign(RS256, pair.privateKey, new TextEncoder().encode(`${head64}.${body64}`));
    const seen = install(canned());
    const github = vi.mocked(fetch);
    const answerGithub = github.getMockImplementation() as (url: string, init?: RequestInit) => Promise<Response>;
    github.mockImplementation((url, init) =>
      String(url) === ACCESS_CERTS_URL
        ? Promise.resolve(Response.json({ keys: [{ ...jwk, kid: KID }] }))
        : answerGithub(String(url), init),
    );
    vi.useFakeTimers({ now: NOW, toFake: ["Date"] });
    const site = vi.fn(() => Promise.resolve(new Response("from the site")));
    const env: Env = { SITE: { fetch: site } as unknown as Fetcher, ACCESS_AUD: AUD, GITHUB_READ_TOKEN: SECRET };
    return { token: `${head64}.${body64}.${base64url(new Uint8Array(signature))}`, seen, site, env };
  }

  const get = (env: Env, token: string | null, method = "GET"): Promise<Response> =>
    worker.fetch(
      new Request(`https://admin.jackioh.com${PIPELINE_PATH}`, { method, headers: token === null ? {} : { [ACCESS_TOKEN_HEADER]: token } }) as Parameters<typeof worker.fetch>[0],
      env,
      { waitUntil: (): void => undefined, passThroughOnException: (): void => undefined } as unknown as ExecutionContext,
    );

  it("is never forwarded by `forwards`, whatever the method, though `/api/admin/` is", () => {
    for (const method of ["GET", "POST", "PUT", "DELETE"]) expect(forwards(method, PIPELINE_PATH)).toBe(false);
    expect(forwards("GET", "/api/admin/pipeline/extra")).toBe(true);
  });

  it("answers JSON from the Worker itself and never calls SITE, with a second call inside ten minutes asking GitHub nothing", async () => {
    const { token, seen, site, env } = await setup();

    const first = await get(env, token);
    expect(first.status).toBe(200);
    expect(first.headers.get("X-Frame-Options")).toBe("DENY");
    expect(first.headers.get("Cache-Control")).toBe("no-store");
    const body = (await first.json()) as PipelineResponse;
    expect(body.branches.available).toBe(true);
    expect(body.mainSuperRuns.available).toBe(true);

    const requests = seen.length;
    const second = await get(env, token);
    expect(second.status).toBe(200);
    expect(seen).toHaveLength(requests);
    expect(site).not.toHaveBeenCalled();
  });

  it("answers 403 without Access's token, and reads nothing from GitHub for it", async () => {
    const { seen, site, env } = await setup();

    const answer = await get(env, null);

    expect(answer.status).toBe(403);
    expect(seen.filter((request) => request.url.startsWith(GITHUB_API))).toHaveLength(0);
    expect(site).not.toHaveBeenCalled();
  });

  it("answers any other method 405 and never forwards it to the server's `/api/admin/` prefix", async () => {
    const { token, site, env } = await setup();
    for (const method of ["POST", "PUT", "DELETE"]) {
      const answer = await get(env, token, method);
      expect(answer.status, method).toBe(405);
      expect(answer.headers.get("Allow")).toBe("GET");
    }
    expect(site).not.toHaveBeenCalled();
  });
});
