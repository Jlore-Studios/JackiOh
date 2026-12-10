// #6028: `GET /api/admin/pipeline`, which this Worker answers itself: what is live where, the super runs,
// the alerts that are open, and the hosts' and the gather lane's figures. It never calls `SITE`, so it wakes
// no container. GitHub's REST API gives the branches, the runs, the deploys and the issues (`GITHUB_READ_TOKEN`,
// read-only); the data branch (`.github/ci/pipeline_data.py`) gives the figures, read from raw.githubusercontent.com.
// The answer is held PIPELINE_CACHE_TTL_SECONDS, and every part is read on its own: one that cannot be read says why
// and the rest still answer.

import {
  PIPELINE_BRANCHES,
  type BranchHead,
  type FailedJob,
  type GatherDay,
  type Part,
  type PipelineAlert,
  type PipelineBranch,
  type PipelineResponse,
  type SiteDeploy,
  type SuperRun,
  type UsageRow,
} from "../src/types.ts";

/** The answer is read again at most this often. */
export const PIPELINE_CACHE_TTL_SECONDS = 600;

export const GITHUB_REPOSITORY = "Jlore-Studios/JackiOh";
export const GITHUB_API = "https://api.github.com";
export const GITHUB_RAW = "https://raw.githubusercontent.com";
export const GITHUB_API_VERSION = "2022-11-28";

/** `.github/ci/pipeline_data.py`'s branch and its two readings. */
export const DATA_BRANCH = "_pipeline-data";
export const USAGE_FILE = "hosts/usage.json";
export const GATHER_LEDGER_DIR = "gather";

export const SUPER_WORKFLOW = "super.yml";
export const STAGING_ENVIRONMENT = "staging";
export const PRODUCTION_WORKFLOW = "promote-production.yml";
/** The production workflow's job that deploys; the run's other jobs may pass without one. */
export const PRODUCTION_DEPLOY_JOB = "build and deploy to Cloudflare";

/** How many of each are read: the newest super runs a branch shows, the staging deployments looked through for a good one. */
export const SUPER_RUNS_SHOWN = 5;
export const DEPLOYS_LOOKED_AT = 5;
/**
 * Production's promotion workflow runs on every green push to `main` and most of its runs skip the deploy job, so
 * the run that deployed is looked for through pages of this many runs, DEPLOY_RUN_PAGES at most, asking for the jobs
 * of DEPLOY_RUNS_AT_ONCE runs at a time.
 */
export const DEPLOY_RUNS_PER_PAGE = 100;
export const DEPLOY_RUN_PAGES = 3;
export const DEPLOY_RUNS_AT_ONCE = 10;
export const ISSUES_PER_PAGE = 100;
export const ISSUE_PAGES_READ = 3;
export const JOBS_PER_PAGE = 100;
/** How many promotions back `_production`'s first-parent chain is walked to find the deployed commit. */
export const PRODUCTION_CHAIN_STEPS = 30;
/** Conclusions that are not a failure (`crates/server/src/api/ci_runs.rs`'s JOB_PASSED); a timed-out job ends `cancelled`. */
export const JOB_PASSED: readonly string[] = ["success", "skipped", "neutral"];
const didNotFail = (conclusion: unknown): boolean => typeof conclusion === "string" && JOB_PASSED.includes(conclusion);

/** The newest days the charts take. */
export const USAGE_DAYS_SHOWN = 60;
export const GATHER_DAYS_SHOWN = 14;

const MS_PER_SECOND = 1000;
const MS_PER_HOUR = 3_600_000;
const MS_PER_DAY = 86_400_000;

/**
 * The issues the pipeline's alerts open, by their fixed titles (`super.yml`'s DAILY_TITLE, CANDIDATE_TITLE and
 * FINDINGS_TITLE, `promote-production.yml`'s PROMOTION_TITLE, `scripts/deploy-rollback.sh`'s two for each site,
 * `gather.yml`'s and `gather-production.yml`'s, `winrates-refresh.yml`'s and the startup watch's). The host
 * alerts' titles carry a figure and are not here.
 */
export const ALERT_TITLES: readonly string[] = [
  "CI: daily super run failed",
  "CI: super run failed on a production candidate",
  "CI: super run's report-only jobs failed",
  "CI: production promotion failed",
  "CI: staging deploy rolled back",
  "CI: staging deploy failed its live check",
  "CI: production deploy rolled back",
  "CI: production deploy failed its live check",
  "Gather: a gather run failed",
  "Gather: a day of gather games was not filed",
  "Gather: a filing's batches were not written to the ledger",
  "Win rates: the refresh has stalled",
  "Workflows GitHub could not start",
];

export const NO_TOKEN_REASON = "GITHUB_READ_TOKEN is not set on this Worker, so GitHub is not asked.";

/** Read from the Worker's environment (index.ts's `Env`). */
export type PipelineEnv = { GITHUB_READ_TOKEN?: string };

type Json = Record<string, unknown>;

/** A part that cannot be read: its message is shown as it is. */
class Unreadable extends Error {}

const available = <T>(value: T): Part<T> => ({ available: true, value });
const unavailable = (reason: string): Part<never> => ({ available: false, reason });

function object(value: unknown): Json {
  if (typeof value !== "object" || value === null || Array.isArray(value)) throw new Unreadable("an answer was not an object");
  return value as Json;
}

const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

function text(from: Json, name: string): string {
  const value = from[name];
  if (typeof value !== "string") throw new Unreadable(`an answer has no \`${name}\``);
  return value;
}

function number(from: Json, name: string): number {
  const value = from[name];
  if (typeof value !== "number" || !Number.isFinite(value)) throw new Unreadable(`an answer has no \`${name}\` number`);
  return value;
}

const numberOrNull = (from: Json, name: string): number | null => {
  const value = from[name];
  return typeof value === "number" && Number.isFinite(value) ? value : null;
};

function dateMs(value: unknown): number {
  const ms = typeof value === "string" ? Date.parse(value) : Number.NaN;
  if (Number.isNaN(ms)) throw new Unreadable("an answer has no date");
  return ms;
}

/** A commit object's committer date, from either GitHub's commit shape. */
const committedAt = (commit: unknown): number => dateMs(object(object(object(commit)["commit"])["committer"])["date"]);

const encoded = (name: string): string => encodeURIComponent(name);

function reasonOf(cause: unknown): string {
  return cause instanceof Unreadable ? cause.message : "the request failed";
}

function githubHeaders(token: string): Record<string, string> {
  return {
    accept: "application/vnd.github+json",
    authorization: `Bearer ${token}`,
    "user-agent": "jackioh-admin",
    "x-github-api-version": GITHUB_API_VERSION,
  };
}

/** One GET of GitHub's REST API. Never puts the token in a message. */
async function github(path: string, token: string): Promise<unknown> {
  let answer: Response;
  try {
    answer = await fetch(`${GITHUB_API}${path}`, { headers: githubHeaders(token) });
  } catch {
    throw new Unreadable(`GitHub could not be reached for ${path}`);
  }
  if (!answer.ok) throw new Unreadable(`GitHub answered ${String(answer.status)} for ${path}`);
  try {
    return (await answer.json()) as unknown;
  } catch {
    throw new Unreadable(`GitHub's answer for ${path} was not JSON`);
  }
}

/** A file of the data branch, or null when the branch has none (yet). */
async function dataFile(path: string, token: string | undefined): Promise<string | null> {
  const url = `${GITHUB_RAW}/${GITHUB_REPOSITORY}/${DATA_BRANCH}/${path}`;
  let answer: Response;
  try {
    answer = await fetch(url, { headers: token === undefined ? {} : { authorization: `Bearer ${token}` } });
  } catch {
    throw new Unreadable(`the data branch could not be reached for ${path}`);
  }
  if (answer.status === 404) return null;
  if (!answer.ok) throw new Unreadable(`the data branch answered ${String(answer.status)} for ${path}`);
  return answer.text();
}

async function branchHead(name: PipelineBranch, token: string): Promise<{ commit: string; committedAt: number }> {
  const found = object(await github(`/repos/${GITHUB_REPOSITORY}/branches/${encoded(name)}`, token));
  const commit = object(found["commit"]);
  return { commit: text(commit, "sha"), committedAt: committedAt(commit) };
}

/** How far `name` trails `ahead`: its commits, and the hours from their newest shared commit to `ahead`'s head. */
async function trailing(
  name: PipelineBranch,
  ahead: PipelineBranch,
  aheadAt: number,
  token: string,
): Promise<{ behind: number | null; hoursBehind: number | null }> {
  try {
    const compared = object(
      await github(`/repos/${GITHUB_REPOSITORY}/compare/${encoded(name)}...${encoded(ahead)}?per_page=1`, token),
    );
    const base = committedAt(compared["merge_base_commit"]);
    return { behind: number(compared, "ahead_by"), hoursBehind: Math.max(0, Math.round((aheadAt - base) / MS_PER_HOUR)) };
  } catch {
    return { behind: null, hoursBehind: null };
  }
}

async function branches(token: string): Promise<BranchHead[]> {
  const heads = await Promise.all(PIPELINE_BRANCHES.map((name) => branchHead(name, token)));
  return Promise.all(
    PIPELINE_BRANCHES.map(async (branch, index): Promise<BranchHead> => {
      const head = heads[index];
      const before = heads[index - 1];
      const beforeName = PIPELINE_BRANCHES[index - 1];
      if (head === undefined) throw new Unreadable("a branch has no head");
      const gap =
        before === undefined || beforeName === undefined
          ? { behind: null, hoursBehind: null }
          : await trailing(branch, beforeName, before.committedAt, token);
      return { branch, commit: head.commit, committedAt: head.committedAt, ...gap };
    }),
  );
}

/** The newest successful deployment of staging's GitHub environment (deploy-staging.yml's job records each). */
async function stagingDeploy(token: string): Promise<SiteDeploy | null> {
  const deployments = list(
    await github(
      `/repos/${GITHUB_REPOSITORY}/deployments?environment=${STAGING_ENVIRONMENT}&per_page=${String(DEPLOYS_LOOKED_AT)}`,
      token,
    ),
  );
  for (const entry of deployments) {
    const deployment = object(entry);
    const statuses = list(
      await github(`/repos/${GITHUB_REPOSITORY}/deployments/${String(number(deployment, "id"))}/statuses?per_page=1`, token),
    );
    const latest = statuses[0] === undefined ? null : object(statuses[0]);
    if (latest !== null && latest["state"] === "success") {
      return { commit: text(deployment, "sha"), at: dateMs(latest["created_at"]) };
    }
  }
  return null;
}

/**
 * The newest production promotion run whose deploy job passed. That run's own `head_sha` is the default branch's
 * (a `workflow_run` runs there), so the commit is `_production`'s head as of the deploy job's start, which is what
 * the job checked out.
 */
async function productionDeploy(token: string): Promise<SiteDeploy | null> {
  for (let page = 1; page <= DEPLOY_RUN_PAGES; page += 1) {
    const runs = list(
      object(
        await github(
          `/repos/${GITHUB_REPOSITORY}/actions/workflows/${PRODUCTION_WORKFLOW}/runs?status=success&per_page=${String(DEPLOY_RUNS_PER_PAGE)}&page=${String(page)}`,
          token,
        ),
      )["workflow_runs"],
    ).map(object);
    for (let from = 0; from < runs.length; from += DEPLOY_RUNS_AT_ONCE) {
      const batch = runs.slice(from, from + DEPLOY_RUNS_AT_ONCE);
      const started = await Promise.all(batch.map((run) => deployStartedAt(run, token)));
      const found = started.findIndex((at) => at !== null);
      const run = batch[found];
      const startedAt = started[found];
      if (found >= 0 && run !== undefined && startedAt !== null && startedAt !== undefined) {
        return deployAt(run, startedAt, token);
      }
    }
    if (runs.length < DEPLOY_RUNS_PER_PAGE) break;
  }
  return null;
}

/** When the run's deploy job started, or null when that job did not pass. */
async function deployStartedAt(run: Json, token: string): Promise<number | null> {
  const jobs = object(
    await github(
      `/repos/${GITHUB_REPOSITORY}/actions/runs/${String(number(run, "id"))}/jobs?filter=latest&per_page=${String(JOBS_PER_PAGE)}`,
      token,
    ),
  );
  for (const entry of list(jobs["jobs"])) {
    const job = object(entry);
    if (job["name"] === PRODUCTION_DEPLOY_JOB && job["conclusion"] === "success") {
      const at = dateMs(job["started_at"]);
      return at > 0 ? at : null;
    }
  }
  return null;
}

/**
 * `_production`'s head as of `startedAt`: the newest commit on its first-parent chain dated no later than then.
 * The first-parent chain is the branch's own promotions (each a merge commit); a commit listing would also walk the
 * second parents, main commits a later promotion brought in that were never live.
 */
async function deployAt(run: Json, startedAt: number, token: string): Promise<SiteDeploy | null> {
  let commit = object(await github(`/repos/${GITHUB_REPOSITORY}/commits/${encoded("_production")}`, token));
  for (let step = 0; step < PRODUCTION_CHAIN_STEPS; step += 1) {
    if (committedAt(commit) <= startedAt) return { commit: text(commit, "sha"), at: dateMs(run["updated_at"]) };
    const parent = list(commit["parents"])[0];
    if (parent === undefined) return null;
    commit = object(await github(`/repos/${GITHUB_REPOSITORY}/commits/${text(object(parent), "sha")}`, token));
  }
  return null;
}

async function failedJobs(runId: number, token: string): Promise<FailedJob[]> {
  const jobs = object(
    await github(
      `/repos/${GITHUB_REPOSITORY}/actions/runs/${String(runId)}/jobs?filter=latest&per_page=${String(JOBS_PER_PAGE)}`,
      token,
    ),
  );
  return list(jobs["jobs"])
    .map(object)
    .filter((job) => job["status"] === "completed" && !didNotFail(job["conclusion"]))
    .map((job) => ({ name: text(job, "name"), url: text(job, "html_url") }));
}

/** The newest super runs of one branch and event, a failed one with the jobs that failed. */
async function superRuns(branch: string, event: string, token: string): Promise<SuperRun[]> {
  const found = object(
    await github(
      `/repos/${GITHUB_REPOSITORY}/actions/workflows/${SUPER_WORKFLOW}/runs?branch=${encoded(branch)}&event=${encoded(event)}&per_page=${String(SUPER_RUNS_SHOWN)}`,
      token,
    ),
  );
  return Promise.all(
    list(found["workflow_runs"])
      .slice(0, SUPER_RUNS_SHOWN)
      .map(async (entry): Promise<SuperRun> => {
        const run = object(entry);
        const id = number(run, "id");
        const conclusion = typeof run["conclusion"] === "string" ? run["conclusion"] : null;
        return {
          id,
          status: text(run, "status"),
          conclusion,
          sha: text(run, "head_sha"),
          createdAt: dateMs(run["created_at"]),
          url: text(run, "html_url"),
          failedJobs: conclusion !== null && !didNotFail(conclusion) ? await failedJobs(id, token) : [],
        };
      }),
  );
}

/** The open issues whose titles are the alerts' fixed ones, newest first. */
async function alerts(token: string): Promise<PipelineAlert[]> {
  const found: PipelineAlert[] = [];
  for (let page = 1; page <= ISSUE_PAGES_READ; page += 1) {
    const issues = list(
      await github(
        `/repos/${GITHUB_REPOSITORY}/issues?state=open&sort=created&direction=desc&per_page=${String(ISSUES_PER_PAGE)}&page=${String(page)}`,
        token,
      ),
    ).map(object);
    for (const issue of issues) {
      // The issues route lists pull requests too.
      if (issue["pull_request"] !== undefined) continue;
      const title = text(issue, "title");
      if (!ALERT_TITLES.includes(title)) continue;
      found.push({ number: number(issue, "number"), title, url: text(issue, "html_url"), createdAt: dateMs(issue["created_at"]) });
    }
    if (issues.length < ISSUES_PER_PAGE) break;
  }
  return found;
}

const FIGURES = {
  databaseMb: "database_mb",
  awakeHours: "awake_hours",
  diskIoPercent: "disk_io_percent",
  egressGb: "egress_gb",
  usageDollars: "usage_dollars",
} as const;

/** `hosts/usage.json`'s rows: a row without a day and a site is skipped, and a figure it does not carry is null. */
function usageRows(file: string): UsageRow[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(file) as unknown;
  } catch {
    throw new Unreadable("the usage file is not JSON");
  }
  if (!Array.isArray(parsed)) throw new Unreadable("the usage file is not a list of rows");
  const rows: UsageRow[] = [];
  for (const entry of parsed as unknown[]) {
    if (typeof entry !== "object" || entry === null) continue;
    const row = entry as Json;
    const { day, site } = row;
    if (typeof day !== "string" || typeof site !== "string" || Number.isNaN(Date.parse(day))) continue;
    rows.push({
      day,
      site,
      databaseMb: numberOrNull(row, FIGURES.databaseMb),
      awakeHours: numberOrNull(row, FIGURES.awakeHours),
      diskIoPercent: numberOrNull(row, FIGURES.diskIoPercent),
      egressGb: numberOrNull(row, FIGURES.egressGb),
      usageDollars: numberOrNull(row, FIGURES.usageDollars),
    });
  }
  const newest = rows.reduce((latest, row) => Math.max(latest, Date.parse(row.day)), 0);
  const oldest = newest - (USAGE_DAYS_SHOWN - 1) * MS_PER_DAY;
  return rows.filter((row) => Date.parse(row.day) >= oldest).sort((a, b) => a.day.localeCompare(b.day) || a.site.localeCompare(b.site));
}

/** The sites the gather filing folds each day into (gather-production.yml's `for site in staging production`). */
export const GATHER_SITES: readonly string[] = ["staging", "production"];

/**
 * `gather/<YYYY-MM>.jsonl`'s lines (`.github/ci/gather_ledger.py`). `played` is the sum of each part's last attempt
 * (a part played again writes its line again, and the ledger's own reader takes the last). `filed` is what the
 * day's version has folded into the site that has folded the fewest of GATHER_SITES, since each day is filed into
 * both databases: a site that has filed nothing yet makes it 0, so a day filed into one site reads as a gap.
 */
function gatherDays(files: string[]): GatherDay[] {
  const parts = new Map<string, { day: string; version: string; attempt: number; played: number }>();
  const filings = new Map<string, number>();
  const keys = new Map<string, { day: string; version: string }>();
  for (const file of files) {
    for (const line of file.split("\n")) {
      let entry: unknown;
      try {
        entry = JSON.parse(line) as unknown;
      } catch {
        continue;
      }
      if (typeof entry !== "object" || entry === null) continue;
      const row = entry as Json;
      const { kind, day, version } = row;
      if ((kind !== "part" && kind !== "filing") || typeof day !== "string" || typeof version !== "string") continue;
      const key = `${day} ${version}`;
      keys.set(key, { day, version });
      if (kind === "part") {
        const partKey = `${String(row["run"])} ${String(row["part"])}`;
        const attempt = numberOrNull(row, "attempt") ?? 0;
        const before = parts.get(partKey);
        if (before === undefined || attempt >= before.attempt) {
          parts.set(partKey, { day, version, attempt, played: numberOrNull(row, "played") ?? 0 });
        }
      } else if (typeof row["site"] === "string") {
        const filingKey = `${key} ${row["site"]}`;
        filings.set(filingKey, (filings.get(filingKey) ?? 0) + (numberOrNull(row, "folded") ?? 0));
      }
    }
  }
  const played = new Map<string, number>();
  for (const part of parts.values()) {
    const key = `${part.day} ${part.version}`;
    keys.set(key, { day: part.day, version: part.version });
    played.set(key, (played.get(key) ?? 0) + part.played);
  }
  const all: GatherDay[] = [...keys.entries()].map(([key, { day, version }]) => ({
    day,
    version,
    played: played.get(key) ?? 0,
    filed: Math.min(...GATHER_SITES.map((site) => filings.get(`${key} ${site}`) ?? 0)),
  }));
  const newest = all.reduce((latest, row) => Math.max(latest, Date.parse(row.day)), 0);
  const oldest = newest - (GATHER_DAYS_SHOWN - 1) * MS_PER_DAY;
  return all
    .filter((row) => Date.parse(row.day) >= oldest)
    .sort((a, b) => a.day.localeCompare(b.day) || a.version.localeCompare(b.version));
}

/** `YYYY-MM` of the month of `ms` and of the one before it, the ledger's two newest files. */
export function ledgerMonths(ms: number): string[] {
  const at = new Date(ms);
  const name = (date: Date): string =>
    `${String(date.getUTCFullYear())}-${String(date.getUTCMonth() + 1).padStart(2, "0")}`;
  return [name(new Date(Date.UTC(at.getUTCFullYear(), at.getUTCMonth() - 1, 1))), name(at)];
}

async function part<T>(read: () => Promise<T>): Promise<Part<T>> {
  try {
    return available(await read());
  } catch (cause) {
    return unavailable(reasonOf(cause));
  }
}

/** A part read through GitHub's REST API, which needs the token. */
function viaGithub<T>(token: string | undefined, read: (token: string) => Promise<T>): Promise<Part<T>> {
  return token === undefined ? Promise.resolve(unavailable(NO_TOKEN_REASON)) : part(() => read(token));
}

async function build(env: PipelineEnv, now: number): Promise<PipelineResponse> {
  const raw = env.GITHUB_READ_TOKEN;
  const token = raw === undefined || raw === "" ? undefined : raw;
  const [branchesPart, staging, production, mainRuns, stagingRuns, alertsPart, usage, gather] = await Promise.all([
    viaGithub(token, branches),
    viaGithub(token, stagingDeploy),
    viaGithub(token, productionDeploy),
    viaGithub(token, (t) => superRuns("main", "schedule", t)),
    viaGithub(token, (t) => superRuns("_staging", "workflow_dispatch", t)),
    viaGithub(token, alerts),
    part(async () => {
      const file = await dataFile(USAGE_FILE, token);
      if (file === null) throw new Unreadable("the data branch has no usage file yet");
      return usageRows(file);
    }),
    part(async () => {
      const files = await Promise.all(ledgerMonths(now).map((month) => dataFile(`${GATHER_LEDGER_DIR}/${month}.jsonl`, token)));
      const found = files.filter((file): file is string => file !== null);
      if (found.length === 0) throw new Unreadable("the data branch has no gather ledger yet");
      return gatherDays(found);
    }),
  ]);
  return {
    generatedAt: now,
    branches: branchesPart,
    stagingDeploy: staging,
    productionDeploy: production,
    mainSuperRuns: mainRuns,
    stagingSuperRuns: stagingRuns,
    alerts: alertsPart,
    usage,
    gather,
  };
}

let held: { at: number; answer: Promise<PipelineResponse> } | null = null;

/** The answer, read again once PIPELINE_CACHE_TTL_SECONDS have passed; callers meanwhile share the one in flight. */
export function pipelineAnswer(env: PipelineEnv, now: number = Date.now()): Promise<PipelineResponse> {
  if (held !== null && now - held.at < PIPELINE_CACHE_TTL_SECONDS * MS_PER_SECOND) return held.answer;
  const answer = build(env, now);
  held = { at: now, answer };
  return answer;
}

/** For the tests: forget the held answer. */
export function forgetPipelineAnswer(): void {
  held = null;
}
