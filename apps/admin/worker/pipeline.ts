// #6028: `GET /api/admin/pipeline`, answered by this Worker itself (it never calls `SITE`). Every part is read on its own.

import {
  PIPELINE_BRANCHES,
  type BotTokenChecks,
  type BranchHead,
  type FailedJob,
  type GatherDay,
  type Part,
  type PipelineAlert,
  type PipelineBranch,
  type PipelineResponse,
  type SiteDeploy,
  type SuperLine,
  type SuperRun,
  type TokenCheck,
  type UsageRow,
  type WaitingIssue,
  type WaitingList,
} from "../src/types.ts";
import { fetchUpstream } from "./headers.ts";

export const PIPELINE_CACHE_TTL_SECONDS = 600;
/** #9316: how soon a part that came back unavailable is asked for again. */
export const PIPELINE_RETRY_SECONDS = 60;

export const GITHUB_REPOSITORY = "Jlore-Studios/JackiOh";
export const GITHUB_API = "https://api.github.com";
export const GITHUB_RAW = "https://raw.githubusercontent.com";
export const GITHUB_WEB = "https://github.com";
export const GITHUB_API_VERSION = "2022-11-28";

export const DATA_BRANCH = "_pipeline-data";
export const USAGE_FILE = "hosts/usage.json";
export const GATHER_LEDGER_DIR = "gather";
/** #6077: where super.yml's `run-line` job appends each `_staging` run's line. */
export const SUPER_LINES_DIR = "super";
/** #6078: spec-fold.yml's daily run replaces this with the issues that wait on a person. */
export const WAITING_FILE = "waiting.json";

export const SUPER_WORKFLOW = "super.yml";
export const STAGING_ENVIRONMENT = "staging";
export const PRODUCTION_WORKFLOW = "promote-production.yml";
export const PRODUCTION_DEPLOY_JOB = "build and deploy to Cloudflare";
/** #6012: spec-fold.yml's token check, by step name; a refusal is either step's `failure` (the check goes on past one). */
export const SPEC_FOLD_WORKFLOW = "spec-fold.yml";
export const TOKEN_STEP = "BOT_GITHUB_TOKEN is accepted";
export const TOKEN_REFUSED_STEP = "a refused BOT_GITHUB_TOKEN fails the run";

/** How many of each are read: the newest super runs a branch shows, the staging deployments looked through for a good one. */
export const SUPER_RUNS_SHOWN = 5;
export const DEPLOYS_LOOKED_AT = 5;
/** Most promotion runs skip the deploy job: look through pages of this many runs, asking for DEPLOY_RUNS_AT_ONCE runs' jobs at a time. */
export const DEPLOY_RUNS_PER_PAGE = 100;
export const DEPLOY_RUN_PAGES = 3;
export const DEPLOY_RUNS_AT_ONCE = 10;
export const ISSUES_PER_PAGE = 100;
export const ISSUE_PAGES_READ = 3;
export const JOBS_PER_PAGE = 100;
export const PRODUCTION_CHAIN_STEPS = 30;
/** The spec-fold runs on `main` looked through for the token's checks. */
export const TOKEN_RUNS_LOOKED_AT = 10;
/** The newest super run lines shown. */
export const SUPER_LINES_SHOWN = 20;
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
 * The issues the pipeline's alerts open, by fixed title; the host alerts' titles carry a figure and are left out.
 * `pipeline-sources.test.ts` holds it to every title beginning `CI: `, `Gather: ` or `Win rates: ` that the workflows
 * and `.github/ci/owner_check.py` set (#8881).
 */
export const ALERT_TITLES: readonly string[] = [
  "CI: daily super run failed",
  "CI: super run failed on a production candidate",
  "CI: super run's report-only jobs failed",
  "CI: production promotion failed",
  "CI: staging deploy rolled back",
  "CI: staging deploy failed its live check",
  "CI: staging promotion failed",
  "CI: production deploy rolled back",
  "CI: production deploy failed its live check",
  "CI: GitHub releases failed",
  "CI: a patches promotion or log is stuck",
  "CI: a guarded workflow's scheduled run was skipped",
  "Gather: a gather run failed",
  "Gather: a day of gather games was not filed",
  "Gather: a filing's batches were not written to the ledger",
  "Gather: a filing's statistics files were not written back",
  "Win rates: the refresh has stalled",
  "Workflows GitHub could not start",
];
/** Who opens every alert above: the workflows' GITHUB_TOKEN, as REST's `user.login`. */
export const ALERT_AUTHOR = "github-actions[bot]";

export const NO_TOKEN_REASON = "GITHUB_READ_TOKEN is not set on this Worker, so GitHub is not asked.";

export type PipelineEnv = { GITHUB_READ_TOKEN?: string };

type Json = Record<string, unknown>;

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

async function github(path: string, token: string): Promise<unknown> {
  const answer = await fetchUpstream(`${GITHUB_API}${path}`, { headers: githubHeaders(token) }, () => new Unreadable(`GitHub could not be reached for ${path}`));
  if (!answer.ok) throw new Unreadable(`GitHub answered ${String(answer.status)} for ${path}`);
  try {
    return (await answer.json()) as unknown;
  } catch {
    throw new Unreadable(`GitHub's answer for ${path} was not JSON`);
  }
}

async function dataFile(path: string, token: string | undefined): Promise<string | null> {
  const url = `${GITHUB_RAW}/${GITHUB_REPOSITORY}/${DATA_BRANCH}/${path}`;
  const answer = await fetchUpstream(url, { headers: token === undefined ? {} : { authorization: `Bearer ${token}` } }, () => new Unreadable(`the data branch could not be reached for ${path}`));
  if (answer.status === 404) return null;
  if (!answer.ok) throw new Unreadable(`the data branch answered ${String(answer.status)} for ${path}`);
  return answer.text();
}

async function branchHead(name: PipelineBranch, token: string): Promise<{ commit: string; committedAt: number }> {
  const found = object(await github(`/repos/${GITHUB_REPOSITORY}/branches/${encoded(name)}`, token));
  const commit = object(found["commit"]);
  return { commit: text(commit, "sha"), committedAt: committedAt(commit) };
}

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

/** The newest promotion run whose deploy job passed; its `head_sha` is `main`'s, so the commit comes from `_production`'s chain. */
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

/** `_production`'s head at `startedAt`: first-parent chain only, as a commit listing also walks second parents never live. */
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
      const opener = issue["user"];
      if (typeof opener !== "object" || opener === null || (opener as Json)["login"] !== ALERT_AUTHOR) continue;
      found.push({ number: number(issue, "number"), title, url: text(issue, "html_url"), createdAt: dateMs(issue["created_at"]) });
    }
    if (issues.length < ISSUES_PER_PAGE) break;
  }
  return found;
}

/** One run's token check, or null when it did not answer. */
async function tokenCheck(run: Json, token: string): Promise<TokenCheck | null> {
  const jobs = object(
    await github(
      `/repos/${GITHUB_REPOSITORY}/actions/runs/${String(number(run, "id"))}/jobs?filter=latest&per_page=${String(JOBS_PER_PAGE)}`,
      token,
    ),
  );
  for (const job of list(jobs["jobs"]).map(object)) {
    const steps = list(job["steps"]).filter((step): step is Json => typeof step === "object" && step !== null);
    const check = steps.find((step) => step["name"] === TOKEN_STEP);
    if (check === undefined) continue;
    if (check["status"] !== "completed" || (check["conclusion"] !== "success" && check["conclusion"] !== "failure")) return null;
    const refused =
      check["conclusion"] === "failure" ||
      steps.some((step) => step["name"] === TOKEN_REFUSED_STEP && step["conclusion"] === "failure");
    return { accepted: !refused, at: dateMs(check["completed_at"] ?? run["updated_at"]), url: text(run, "html_url") };
  }
  return null;
}

/** #6012: the newest check of the token, and the newest it passed, from the newest completed spec-fold runs on `main`. */
async function botToken(token: string): Promise<BotTokenChecks> {
  const runs = list(
    object(
      await github(
        `/repos/${GITHUB_REPOSITORY}/actions/workflows/${SPEC_FOLD_WORKFLOW}/runs?branch=main&status=completed&per_page=${String(TOKEN_RUNS_LOOKED_AT)}`,
        token,
      ),
    )["workflow_runs"],
  ).map(object);
  let latest: TokenCheck | null = null;
  for (const run of runs.slice(0, TOKEN_RUNS_LOOKED_AT)) {
    const check = await tokenCheck(run, token);
    if (check === null) continue;
    latest ??= check;
    if (check.accepted) return { latest, lastAccepted: check };
  }
  return { latest, lastAccepted: null };
}

const textOr = (from: Json, name: string, otherwise: string): string => {
  const value = from[name];
  return typeof value === "string" ? value : otherwise;
};

/** #6077: `super/<YYYY-MM>.jsonl`, a run's last line winning, newest run first. */
function superLines(files: string[]): SuperLine[] {
  const byRun = new Map<number, SuperLine>();
  for (const file of files) {
    for (const line of file.split("\n")) {
      let entry: unknown;
      try {
        entry = JSON.parse(line) as unknown;
      } catch {
        continue;
      }
      if (typeof entry !== "object" || entry === null || Array.isArray(entry)) continue;
      const row = entry as Json;
      const run = numberOrNull(row, "run");
      const date = row["date"];
      if (run === null || typeof date !== "string") continue;
      byRun.set(run, {
        date,
        run,
        url: `${GITHUB_WEB}/${GITHUB_REPOSITORY}/actions/runs/${String(run)}`,
        commit: textOr(row, "commit", ""),
        halves: textOr(row, "halves", ""),
        gating: textOr(row, "gating", ""),
        findings: numberOrNull(row, "findings"),
        oldestDays: numberOrNull(row, "oldest_days"),
      });
    }
  }
  return [...byRun.values()].sort((a, b) => b.run - a.run).slice(0, SUPER_LINES_SHOWN);
}

/** #6078: `waiting.json`; an entry without its number, title or days is skipped. */
function waitingList(file: string): WaitingList {
  let parsed: unknown;
  try {
    parsed = JSON.parse(file) as unknown;
  } catch {
    throw new Unreadable("the list of what waits is not JSON");
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) throw new Unreadable("the list of what waits is not an object");
  const held = parsed as Json;
  const issues: WaitingIssue[] = [];
  for (const entry of list(held["waiting"])) {
    if (typeof entry !== "object" || entry === null) continue;
    const row = entry as Json;
    const issueNumber = numberOrNull(row, "number");
    const days = numberOrNull(row, "days");
    const title = row["title"];
    if (issueNumber === null || days === null || typeof title !== "string") continue;
    issues.push({
      number: issueNumber,
      title,
      url: textOr(row, "url", ""),
      days,
      assignees: list(row["assignees"]).filter((login): login is string => typeof login === "string"),
    });
  }
  return { at: dateMs(held["at"]), issues };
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

/** `gather/<YYYY-MM>.jsonl` (`.github/ci/gather_ledger.py`): `played` sums each part's last attempt; `filed` is the fewest `folded` of GATHER_SITES. */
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

function viaGithub<T>(token: string | undefined, read: (token: string) => Promise<T>): Promise<Part<T>> {
  return token === undefined ? Promise.resolve(unavailable(NO_TOKEN_REASON)) : part(() => read(token));
}

/** #9316: one part's last read: when it started, and whether it has finished as unavailable. */
type Hold = { at: number; read: Promise<Part<unknown>>; failed: boolean };

const holds = new Map<keyof PipelineResponse, Hold>();

const due = (hold: Hold, now: number): boolean =>
  now - hold.at >= (hold.failed ? PIPELINE_RETRY_SECONDS : PIPELINE_CACHE_TTL_SECONDS) * MS_PER_SECOND;

/** The part's held read, or a new one once that is due; a read still in flight is shared until the ten minutes are up. */
function holding<T>(name: keyof PipelineResponse, now: number, read: () => Promise<Part<T>>): Promise<Part<T>> {
  const before = holds.get(name);
  if (before !== undefined && !due(before, now)) return before.read as Promise<Part<T>>;
  const hold: Hold & { read: Promise<Part<T>> } = { at: now, read: read(), failed: false };
  void hold.read.then((answered) => {
    hold.failed = !answered.available;
  });
  holds.set(name, hold);
  return hold.read;
}

/** Reads the parts that are due and keeps the others. Every part is claimed before the first `await`. */
async function build(env: PipelineEnv, now: number): Promise<PipelineResponse> {
  const raw = env.GITHUB_READ_TOKEN;
  const token = raw === undefined || raw === "" ? undefined : raw;
  const reads = Promise.all([
    holding("branches", now, () => viaGithub(token, branches)),
    holding("stagingDeploy", now, () => viaGithub(token, stagingDeploy)),
    holding("productionDeploy", now, () => viaGithub(token, productionDeploy)),
    holding("mainSuperRuns", now, () => viaGithub(token, (t) => superRuns("main", "schedule", t))),
    holding("stagingSuperRuns", now, () => viaGithub(token, (t) => superRuns("_staging", "workflow_dispatch", t))),
    holding("alerts", now, () => viaGithub(token, alerts)),
    holding("botToken", now, () => viaGithub(token, botToken)),
    holding("usage", now, () =>
      part(async () => {
        const file = await dataFile(USAGE_FILE, token);
        if (file === null) throw new Unreadable("the data branch has no usage file yet");
        return usageRows(file);
      }),
    ),
    holding("gather", now, () =>
      part(async () => {
        const files = await Promise.all(ledgerMonths(now).map((month) => dataFile(`${GATHER_LEDGER_DIR}/${month}.jsonl`, token)));
        const found = files.filter((file): file is string => file !== null);
        if (found.length === 0) throw new Unreadable("the data branch has no gather ledger yet");
        return gatherDays(found);
      }),
    ),
    holding("superLines", now, () =>
      part(async () => {
        const files = await Promise.all(ledgerMonths(now).map((month) => dataFile(`${SUPER_LINES_DIR}/${month}.jsonl`, token)));
        const found = files.filter((file): file is string => file !== null);
        if (found.length === 0) throw new Unreadable("the data branch has no super run lines yet");
        return superLines(found);
      }),
    ),
    holding("waiting", now, () =>
      part(async () => {
        const file = await dataFile(WAITING_FILE, token);
        if (file === null) throw new Unreadable("the data branch has no list of what waits yet");
        return waitingList(file);
      }),
    ),
  ]);
  // #9316: the oldest of the reads held, taken before a later request replaces any of them.
  const generatedAt = Math.min(...[...holds.values()].map((hold) => hold.at));
  const [branchesPart, staging, production, mainRuns, stagingRuns, alertsPart, tokenPart, usage, gather, lines, waiting] = await reads;
  return {
    generatedAt,
    branches: branchesPart,
    stagingDeploy: staging,
    productionDeploy: production,
    mainSuperRuns: mainRuns,
    stagingSuperRuns: stagingRuns,
    alerts: alertsPart,
    usage,
    gather,
    botToken: tokenPart,
    superLines: lines,
    waiting,
  };
}

let held: Promise<PipelineResponse> | null = null;

/** The same answer until some part is due; then a new one, and an answer already handed out stays as it was. */
export function pipelineAnswer(env: PipelineEnv, now: number = Date.now()): Promise<PipelineResponse> {
  if (held === null || [...holds.values()].some((hold) => due(hold, now))) held = build(env, now);
  return held;
}

/** For the tests: forget the held answer and its parts. */
export function forgetPipelineAnswer(): void {
  held = null;
  holds.clear();
}
