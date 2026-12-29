// scripts/promote-production.sh (promote-production.yml): production follows the super run on
// `_staging` (#3275); a passing daily run merges its commit at once. `/promote` opens a pull request
// merged once super passes on it; `/skip-super` merges at once (#2750). Each case runs the real script
// in a throwaway clone, with a `gh` stand-in that keeps state in JSON and merges for real with git.

import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it, vi } from "vitest";

// Each run is a clone and a dozen processes.
vi.setConfig({ testTimeout: 60_000 });

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const SCRIPT = join(ROOT, "scripts/promote-production.sh");
const WORKFLOW = readFileSync(join(ROOT, ".github/workflows/promote-production.yml"), "utf8");
const SUPER = readFileSync(join(ROOT, ".github/workflows/super.yml"), "utf8");
const LABEL = "production merge";
// Both people, and `human` so the night bot never picks these up.
const PEOPLE = ["jgoetzmann", "MaxGoetzmann"];

// The stand-in for `gh`

const FAKE_GH = String.raw`#!/usr/bin/env node
const fs = require("fs");
const path = require("path");
const cp = require("child_process");
const dir = process.env.FAKE_GH_DIR;
const origin = process.env.FAKE_GH_ORIGIN;
const file = path.join(dir, "state.json");
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
const VALUE = new Set(["--title", "--label", "--body-file", "--body", "--base", "--head", "--state", "--limit", "--json", "--jq",
  "--reason", "--comment", "--color", "--description", "--workflow", "--branch", "--event", "--status", "--commit",
  "--match-head-commit", "--assignee", "-X", "-f", "--search"]);
const pos = [];
const flag = {};
for (let i = 0; i < argv.length; i++) {
  const a = argv[i];
  if (VALUE.has(a)) (flag[a] = flag[a] || []).push(argv[++i]);
  else if (a.startsWith("-")) flag[a] = [true];
  else pos.push(a);
}
const f = (k) => (flag[k] ? flag[k][0] : undefined);
const iso = () => new Date(Number(process.env.NOW) * 1000).toISOString().replace(/\.\d+Z$/, "Z");
const git = (cwd, ...a) =>
  cp.execFileSync("git", ["-c", "user.name=gh", "-c", "user.email=gh@example.com", "-c", "commit.gpgsign=false", ...a], { cwd, encoding: "utf8" }).trim();
// What a call prints goes out only after its state is saved (the last line). The script reads the
// comments through a process substitution and reacts to each one while that call is still running,
// so a call that printed first and saved last overwrote the reaction saved in between.
let printed = "";
function out(data) {
  if (f("--jq") === undefined) return void (printed += JSON.stringify(data) + "\n");
  const r = cp.spawnSync("jq", ["-r", f("--jq")], { input: JSON.stringify(data), encoding: "utf8" });
  if (r.status !== 0) { process.stderr.write(r.stderr); process.exit(1); }
  printed += r.stdout;
}
const bot = (n, body) => st.issues.find((i) => i.number === n).comments.push({ id: st.nextComment++, login: "github-actions[bot]", type: "Bot", assoc: "NONE", at: iso(), body });
const issue = (n) => st.issues.find((i) => i.number === Number(n));
st.log.push(argv.join(" "));
if ((st.fail || []).some((prefix) => argv.join(" ").startsWith(prefix))) {
  process.stderr.write("HTTP 403: Resource not accessible by integration\n");
  process.exit(1);
}
const [a, b] = pos;
// Which token each call went out with, and what it was: "pr merge", "issue close", "api DELETE".
st.tokens.push(process.env.GH_TOKEN + " " + a + " " + (a === "api" ? (f("-X") || "GET") : b));
if (a === "run" && b === "list" && f("--workflow") === "super.yml" && f("--commit") === undefined) {
  // The super runs on staging, newest first: the daily promotion's.
  out([...st.stagingSuper].reverse().filter((r) => f("--status") === undefined || r.conclusion === f("--status")));
} else if (a === "run" && b === "list" && f("--workflow") === "super.yml") {
  // The super run on a promotion pull request's head commit, newest first.
  const r = st.super[f("--commit")];
  out(r ? [r] : []);
} else if (a === "run" && b === "list" && f("--workflow") === "ci.yml" && (f("--branch") !== "main" || f("--event") !== "push")) {
  // Production takes only a green push-to-main run, never a merge-queue build (#6039 step 4).
  process.stderr.write("unexpected ci.yml run list\n");
  process.exit(2);
} else if (a === "run" && b === "list" && f("--status") === undefined && f("--commit") === undefined) {
  // Every push-to-main run, for the queue's CI column.
  out([
    ...st.green.map((headSha) => ({ headSha, status: "completed", conclusion: "success" })),
    ...st.failed.map((headSha) => ({ headSha, status: "completed", conclusion: "failure" })),
    ...st.running.map((headSha) => ({ headSha, status: "in_progress", conclusion: null })),
  ]);
} else if (a === "run" && b === "list") {
  const sha = f("--commit") !== undefined ? (st.green.includes(f("--commit")) ? f("--commit") : "") : st.newestGreen;
  out(sha ? [{ headSha: sha }] : []);
} else if (a === "label") {
  if (!st.labels.includes(pos[2])) st.labels.push(pos[2]);
} else if (a === "issue" && b === "list") {
  // By label (the production issue), or by a phrase in the title (the hold's, #6018).
  const phrase = /^in:title "(.+)"$/.exec(f("--search") || "");
  out(st.issues.filter((i) => i.state === "open" && (phrase ? i.title.includes(phrase[1]) : i.labels.includes(f("--label"))))
    .map((i) => ({ number: i.number, title: i.title })));
} else if (a === "issue" && b === "view") {
  out({ body: issue(pos[2]).body, title: issue(pos[2]).title, createdAt: issue(pos[2]).createdAt });
} else if (a === "issue" && b === "create") {
  const number = st.next++;
  st.issues.push({ number, title: f("--title"), body: fs.readFileSync(f("--body-file"), "utf8"), labels: flag["--label"], assignees: (f("--assignee") || "").split(","), state: "open", reason: "", comments: [], createdAt: iso() });
  printed += "https://github.com/acme/game/issues/" + number + "\n";
} else if (a === "issue" && b === "edit") {
  const i = issue(pos[2]);
  if (f("--title") !== undefined) i.title = f("--title");
  if (f("--body-file") !== undefined) i.body = fs.readFileSync(f("--body-file"), "utf8");
} else if (a === "issue" && b === "close") {
  const i = issue(pos[2]);
  i.state = "closed";
  i.reason = f("--reason");
  if (f("--comment") !== undefined) bot(i.number, f("--comment"));
} else if (a === "issue" && b === "comment") {
  bot(Number(pos[2]), f("--body"));
} else if (a === "pr" && b === "list") {
  out(st.prs.filter((p) => p.state === "open" && p.base === f("--base") && (f("--head") === undefined || p.head === f("--head")))
    .map((p) => ({ number: p.number, headRefName: p.head, headRefOid: git(origin, "rev-parse", "refs/heads/" + p.head), isCrossRepository: p.crossRepository === true, author: { login: p.author } })));
} else if (a === "pr" && b === "create") {
  const number = st.next++;
  // Its author, as gh names one: the Actions token's github-actions[bot], or the bot whose token PROMOTE_TOKEN is.
  const author = ["x", "actions"].includes(process.env.GH_TOKEN) ? "app/github-actions" : "jgoetzmann-bot";
  st.prs.push({ number, head: f("--head"), base: f("--base"), title: f("--title"), body: fs.readFileSync(f("--body-file"), "utf8"), labels: flag["--label"], assignees: (f("--assignee") || "").split(","), state: "open", merged: false, comments: [], author });
  printed += "https://github.com/acme/game/pull/" + number + "\n";
} else if (a === "pr" && b === "close") {
  const p = st.prs.find((x) => x.number === Number(pos[2]));
  p.state = "closed";
  if (f("--comment") !== undefined) p.comments.push(f("--comment"));
} else if (a === "pr" && b === "comment") {
  const p = st.prs.find((x) => x.number === Number(pos[2]));
  // lock-conversations.yml locks a thread the bot opened; the Actions token cannot comment on it, the bot can.
  if (p.locked && process.env.GH_TOKEN !== process.env.PROMOTE_TOKEN) {
    process.stderr.write("GraphQL: Unable to create comment because issue is locked (addComment)\n");
    process.exit(1);
  }
  p.comments.push(f("--body"));
} else if (a === "pr" && b === "merge") {
  const p = st.prs.find((x) => x.number === Number(pos[2]));
  if (st.failMerges > 0) { st.failMerges--; fs.writeFileSync(file, JSON.stringify(st)); process.stderr.write("Pull request is not mergeable\n"); process.exit(1); }
  const tmp = fs.mkdtempSync(path.join(dir, "merge-"));
  git(dir, "clone", "-q", origin, tmp);
  if (git(tmp, "rev-parse", "origin/" + p.head) !== f("--match-head-commit")) { process.stderr.write("head moved\n"); process.exit(1); }
  git(tmp, "checkout", "-q", p.base);
  try { git(tmp, "merge", "--no-ff", "-q", "-m", "Merge pull request #" + p.number + " from " + p.head, "origin/" + p.head); }
  catch (e) { process.stderr.write("merge conflict\n"); process.exit(1); }
  git(tmp, "push", "-q", "origin", p.base);
  p.state = "closed"; p.merged = true;
} else if (a === "api") {
  let m;
  if ((m = /^repos\/[^/]+\/[^/]+\/issues\/(\d+)\/comments$/.exec(b))) {
    out(issue(m[1]).comments.map((c) => ({ id: c.id, user: { login: c.login, type: c.type }, author_association: c.assoc, created_at: c.at, body: c.body })));
  } else if ((m = /^repos\/[^/]+\/[^/]+\/issues\/comments\/(\d+)\/reactions$/.exec(b))) {
    st.reactions.push({ comment: Number(m[1]), content: f("-f").replace(/^content=/, "") });
  } else if ((m = /^repos\/[^/]+\/[^/]+\/deployments\?environment=([^&]+)&per_page=(\d+)$/.exec(b))) {
    // Newest first, as GitHub lists them.
    out([...(st.deploys || [])].reverse().filter((d) => d.environment === m[1]).slice(0, Number(m[2])).map((d) => ({ id: d.id, sha: d.sha })));
  } else if ((m = /^repos\/[^/]+\/[^/]+\/deployments\/(\d+)\/statuses\?per_page=1$/.exec(b))) {
    const d = (st.deploys || []).find((x) => x.id === Number(m[1]));
    out(d ? [{ state: d.state }] : []);
  } else if ((m = /^repos\/[^/]+\/[^/]+\/git\/refs\/heads\/(.+)$/.exec(b)) && f("-X") === "DELETE") {
    git(origin, "update-ref", "-d", "refs/heads/" + m[1]);
  } else { process.stderr.write("fake gh: unsupported api call " + argv.join(" ") + "\n"); process.exit(2); }
} else { process.stderr.write("fake gh: unsupported " + argv.join(" ") + "\n"); process.exit(2); }
fs.writeFileSync(file, JSON.stringify(st));
process.stdout.write(printed);
`;

interface Comment { id: number; login: string; type: string; assoc: string; at: string; body: string }
interface Issue { number: number; title: string; body: string; labels: string[]; assignees?: string[]; state: "open" | "closed"; reason: string; comments: Comment[]; createdAt?: string }
interface Pr { number: number; head: string; base: string; title: string; body: string; labels: string[]; assignees?: string[]; state: string; merged: boolean; comments: string[]; locked?: boolean; author?: string; crossRepository?: boolean }
interface SuperRun { databaseId: number; attempt: number; status: string; conclusion: string | null; url: string }
interface StagingSuperRun { databaseId: number; headSha: string; conclusion: string; url: string; displayTitle: string }
/** A GitHub deployment (deploy-staging.yml's job records one a deploy), its latest status's state. */
interface Deploy { id: number; environment: string; sha: string; state: string }
interface Gh {
  next: number;
  nextComment: number;
  issues: Issue[];
  prs: Pr[];
  reactions: { comment: number; content: string }[];
  labels: string[];
  green: string[];
  failed: string[];
  running: string[];
  newestGreen: string;
  super: Record<string, SuperRun>;
  stagingSuper: StagingSuperRun[];
  deploys: Deploy[];
  failMerges: number;
  fail: string[];
  log: string[];
  tokens: string[];
}

// A world: origin, a working copy, the stand-in

interface World { root: string; origin: string; work: string; bin: string; sha: Record<string, string> }
const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

/** The clock every run reads (NOW), and when the world's own commits were made: well before it, so
 * production's last move is older than the rate cap (PROMOTE_EVERY_MINUTES) until a run moves it. A
 * run's merges are dated NOW, as GitHub dates a merge when it makes it. */
const NOW = Date.parse("2026-11-02T18:00:00Z") / 1000;
const NOW_ISO = new Date(NOW * 1000).toISOString();
const MADE = "2026-11-01T00:00:00Z";
const git = (cwd: string, ...args: string[]): string =>
  execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", ...args], {
    cwd,
    encoding: "utf8",
    env: { ...process.env, GIT_AUTHOR_DATE: MADE, GIT_COMMITTER_DATE: MADE },
  }).trim();

const stateFile = (w: World): string => join(w.root, "gh", "state.json");
const gh = (w: World): Gh => JSON.parse(readFileSync(stateFile(w), "utf8")) as Gh;
const edit = (w: World, change: (state: Gh) => void): void => {
  const state = gh(w);
  change(state);
  writeFileSync(stateFile(w), JSON.stringify(state));
};

/** A commit on main; a green one also moves `_staging` to it unless `staged` says otherwise. */
function commit(w: World, name: string, files: Record<string, string>, green = true, subject = `change ${name}`, staged = green): string {
  if (Object.keys(w.sha).length > 0) git(w.work, "checkout", "-q", "main");
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(w.work, file)), { recursive: true });
    writeFileSync(join(w.work, file), text);
  }
  git(w.work, "add", "-A");
  git(w.work, "commit", "-q", "-m", subject);
  git(w.work, "push", "-q", "origin", "main");
  const sha = git(w.work, "rev-parse", "HEAD");
  w.sha[name] = sha;
  if (staged) stage(w, sha);
  edit(w, (s) => {
    if (green) {
      s.green.push(sha);
      s.newestGreen = sha;
    }
  });
  return sha;
}

/** As promote-staging.yml's fast-forward does. */
function stage(w: World, sha: string): void {
  git(w.origin, "update-ref", "refs/heads/_staging", sha);
}

/** crates/cards/patches/patches.json, whose newest entry is the catalog version a commit ships. */
const PATCHES = "crates/cards/patches/patches.json";
const patches = (...versions: string[]): string => `${JSON.stringify(versions.map((version) => ({ version })), null, 2)}\n`;

/** main and staging at c3 (all green), production at c1. */
function world(): World {
  const root = mkdtempSync(join(tmpdir(), "promote-"));
  roots.push(root);
  const w: World = { root, origin: join(root, "origin.git"), work: join(root, "work"), bin: join(root, "bin"), sha: {} };
  mkdirSync(w.bin);
  mkdirSync(join(root, "gh"));
  writeFileSync(join(w.bin, "gh"), FAKE_GH);
  chmodSync(join(w.bin, "gh"), 0o755);
  git(root, "init", "-q", "--bare", "-b", "main", w.origin);
  git(root, "init", "-q", "-b", "main", w.work);
  git(w.work, "remote", "add", "origin", w.origin);
  const empty: Gh = { next: 1, nextComment: 1000, issues: [], prs: [], reactions: [], labels: [], green: [], failed: [], running: [], newestGreen: "", super: {}, stagingSuper: [], deploys: [], failMerges: 0, fail: [], log: [], tokens: [] };
  writeFileSync(stateFile(w), JSON.stringify(empty));
  commit(w, "c1", { [PATCHES]: patches("v0.2.0a", "v0.2.0b"), "app.txt": "one\n" });
  git(w.work, "push", "-q", "origin", `${w.sha.c1}:refs/heads/_production`);
  commit(w, "c2", { "app.txt": "two\n" });
  commit(w, "c3", { "app.txt": "three\n" });
  return w;
}

interface Run { status: number | null; text: string; output: string }
let runs = 0;
function run(w: World, event: string, extra: Record<string, string> = {}): Run {
  const runner = join(w.root, `runner-${++runs}`);
  const output = join(w.root, `output-${runs}`);
  writeFileSync(output, "");
  git(w.root, "clone", "-q", w.origin, runner);
  const result = spawnSync("bash", [SCRIPT], {
    cwd: runner,
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${w.bin}:${process.env.PATH ?? ""}`,
      GITHUB_REPOSITORY: "acme/game",
      GITHUB_STEP_SUMMARY: "/dev/null",
      GITHUB_OUTPUT: output,
      GITHUB_RUN_ID: "",
      GH_TOKEN: "x",
      EVENT: event,
      NOW: String(NOW),
      GIT_AUTHOR_DATE: NOW_ISO,
      GIT_COMMITTER_DATE: NOW_ISO,
      MERGE_RETRY_SECONDS: "0",
      FAKE_GH_DIR: join(w.root, "gh"),
      FAKE_GH_ORIGIN: w.origin,
      INPUT_SHA: "",
      INPUT_SKIP_REASON: "",
      ACTOR: "runner",
      ...extra,
    },
  });
  return { status: result.status, text: `${result.stdout}${result.stderr}`, output: readFileSync(output, "utf8") };
}
const ok = (r: Run): Run => {
  expect(r.status, r.text).toBe(0);
  return r;
};

const issue = (w: World, number: number): Issue => {
  const found = gh(w).issues.find((i) => i.number === number);
  if (found === undefined) throw new Error(`no issue ${number}`);
  return found;
};
const pr = (w: World, number: number): Pr => {
  const found = gh(w).prs.find((p) => p.number === number);
  if (found === undefined) throw new Error(`no pull request ${number}`);
  return found;
};
/** The row of "Where things are" for a site: "| **Production**, jackioh.com | `abc1234` | 3 commit(s) |". */
const site = (i: Issue, name: "Production" | "Staging"): string => i.body.split("\n").find((line) => line.startsWith(`| **${name}**,`)) ?? "";
/** A deployment of staging, newest last; its id is its place. */
const deployStaging = (w: World, sha: string, state = "success"): void =>
  edit(w, (s) => {
    s.deploys.push({ id: s.deploys.length + 1, environment: "staging", sha, state });
  });
const openIssues = (w: World): Issue[] => gh(w).issues.filter((i) => i.state === "open");
const openPrs = (w: World): Pr[] => gh(w).prs.filter((p) => p.state === "open");
const marker = (i: Issue): string => /promote-production (last=\d+ reported=[0-9.-]+)/u.exec(i.body)?.[1] ?? "";
const daily = (i: Issue): string => /promote-production last=\d+ reported=[0-9.-]+ daily=([0-9-]+) -->/u.exec(i.body)?.[1] ?? "";
const production = (w: World): string => git(w.origin, "rev-parse", "refs/heads/_production");
const tree = (w: World, rev: string): string => git(w.origin, "rev-parse", `${rev}^{tree}`);
const head = (w: World, p: Pr): string => git(w.origin, "rev-parse", `refs/heads/${p.head}`);
const short = (sha: string | undefined, n = 7): string => (sha ?? "").slice(0, n);
const lastReply = (w: World): string => issue(w, 1).comments.at(-1)?.body ?? "";
const comment = (w: World, body: string, who: { login?: string; assoc?: string; type?: string } = {}): number => {
  let id = 0;
  edit(w, (s) => {
    id = s.nextComment++;
    s.issues.find((i) => i.number === 1)?.comments.push({ id, login: who.login ?? "maintainer", type: who.type ?? "User", assoc: who.assoc ?? "MEMBER", at: "2026-11-02T17:00:00Z", body });
  });
  return id;
};
const reactions = (w: World, id: number): string[] => gh(w).reactions.filter((r) => r.comment === id).map((r) => r.content);
/** The super run on commit `sha`, as `gh run list --workflow super.yml` reports it. */
const superRun = (w: World, sha: string, conclusion: string | null, attempt = 1, status = "completed"): void =>
  edit(w, (s) => {
    s.super[sha] = { databaseId: 77, attempt, status, conclusion, url: "https://github.com/acme/game/actions/runs/77" };
  });

/** A super run on staging, as `gh run list --workflow super.yml --branch _staging` reports it, named
 * for the halves it ran (super.yml's `run-name`). */
const stagingRun = (w: World, sha: string, id: number, conclusion = "success", displayTitle = "super (gating)"): void =>
  edit(w, (s) => {
    s.stagingSuper.push({ databaseId: id, headSha: sha, conclusion, url: `https://github.com/acme/game/actions/runs/${id}`, displayTitle });
  });
/** NOW, `minutes` later. */
const later = (minutes: number): Record<string, string> => ({ NOW: String(NOW + minutes * 60) });

/** The first run, which opens the production issue, #1. */
function started(): World {
  const w = world();
  ok(run(w, "workflow_run"));
  expect(openIssues(w).map((i) => i.number)).toEqual([1]);
  return w;
}
/** A comment on the production issue, and the run it wakes. */
function say(w: World, body: string, who: { login?: string; assoc?: string; type?: string } = {}): { id: number; run: Run } {
  const id = comment(w, body, who);
  return { id, run: run(w, "issue_comment") };
}
/** `/promote` from a member: the promotion pull request of c3, #2. */
function promoted(): World {
  const w = started();
  ok(say(w, "/promote").run);
  expect(openPrs(w).map((p) => p.number)).toEqual([2]);
  return w;
}

describe("the production issue", () => {
  it("opens one on its first run, labeled and assigned, with the queue and the commands, and moves nothing", () => {
    const w = world();
    const before = production(w);
    const r = ok(run(w, "workflow_run"));
    const [only, ...rest] = openIssues(w);
    expect(rest).toEqual([]);
    expect(only).toMatchObject({ number: 1, title: "Production: commits on main are not live yet", labels: [LABEL, "human"], assignees: PEOPLE });
    expect(marker(only as Issue)).toBe("last=0 reported=-");
    expect(daily(only as Issue)).toBe("-");
    for (const command of ["`/promote`", "`/promote <sha>`", "`/skip-super <reason>`", "`/cancel`"]) {
      expect(only?.body).toContain(`| ${command} |`);
    }
    expect(only?.body).toContain("**Next for production:** the newest full test run (super) on `_staging` that passed every gating job puts the commit it tested live, once 24 hours have passed since production last moved.");
    expect(only?.body).toContain("### How the sites move");
    expect(only?.body).toContain(
      "- **Staging** moves by itself every six hours: the `_staging` branch takes `main`'s newest commit whose checks (`ci.yml`) passed, and the site deploys it. While the full test run on `_staging` is red it holds still, until the night bot's fix closes \"CI: daily super run failed\"; then it takes `main`'s first green commit after that, and the full test run starts on it at once.",
    );
    expect(gh(w).labels).toEqual([LABEL]);
    expect(gh(w).prs).toEqual([]);
    expect(production(w)).toBe(before);
    expect(r.output).not.toContain("promoted=true");
  });

  it("keeps the oldest, the one that stays open, and closes any newer duplicate as not planned", () => {
    const w = started();
    edit(w, (s) => {
      s.issues.push({ number: 9, title: "dup", body: "", labels: [LABEL], state: "open", reason: "", comments: [] });
    });
    ok(run(w, "workflow_run"));
    expect(openIssues(w).map((i) => i.number)).toEqual([1]);
    expect(issue(w, 9)).toMatchObject({ state: "closed", reason: "not planned" });
  });

  it("takes over the countdown's issue: its old state line keeps `last`, so its old comments are not read again", () => {
    const w = world();
    edit(w, (s) => {
      s.issues.push({
        number: 1,
        title: "Merging to production: on hold (was due 2026-11-02 10:00 AM CT)",
        body: "<!-- promote-production due=1793632800 held=1 last=1000 -->\n**Production: on hold.**",
        labels: [LABEL, "human"],
        state: "open",
        reason: "",
        comments: [{ id: 1000, login: "maintainer", type: "User", assoc: "MEMBER", at: "2026-11-02T09:00:00Z", body: "/hold moving to Cloudflare" }],
      });
      s.nextComment = 1001;
      s.next = 2;
    });
    ok(run(w, "workflow_run"));
    expect(issue(w, 1).title).toBe("Production: commits on main are not live yet");
    expect(marker(issue(w, 1))).toBe("last=1000 reported=-");
    expect(issue(w, 1).body).not.toContain("on hold");
    ok(say(w, "/promote").run);
    expect(reactions(w, 1000)).toEqual([]);
    expect(openPrs(w)).toHaveLength(1);
  });

  it("starts its state afresh when someone deleted the state line", () => {
    const w = started();
    edit(w, (s) => {
      const first = s.issues[0];
      if (first !== undefined) first.body = "edited by hand";
    });
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("has lost its state line");
    expect(marker(issue(w, 1))).toBe("last=0 reported=-");
  });

  it("hands over to a fresh issue once it is a week old: the new one carries the state line, the old one is retitled and closed with a link", () => {
    const w = started();
    const { id, run: asked } = say(w, "/cancel");
    ok(asked);
    const aged = (createdAt: string): void =>
      edit(w, (s) => {
        const first = s.issues.find((i) => i.number === 1);
        if (first !== undefined) first.createdAt = createdAt;
      });
    // A second short of seven days: it stays.
    aged("2026-10-26T18:00:01Z");
    ok(run(w, "workflow_run"));
    expect(openIssues(w).map((i) => i.number)).toEqual([1]);

    aged("2026-10-26T18:00:00Z");
    commit(w, "c4", { "app.txt": "four\n" });
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("Opened #2, the production issue from now on; closed #1 (2026-10-26 to 2026-11-02).");
    const [fresh, ...rest] = openIssues(w);
    expect(rest).toEqual([]);
    expect(fresh).toMatchObject({ number: 2, title: "Production: commits on main are not live yet", labels: [LABEL, "human"], assignees: PEOPLE, comments: [] });
    expect(marker(fresh as Issue)).toBe(`last=${id} reported=-`);
    expect(daily(fresh as Issue)).toBe("-");
    expect(site(fresh as Issue, "Production")).toMatch(/\| 3 commit\(s\) \|$/u);
    expect(fresh?.body).toContain(
      "A fresh issue takes over from this one every 7 days, carrying its state, so the thread stays short: [the closed ones](https://github.com/acme/game/issues?q=is%3Aissue+is%3Aclosed+label%3A%22production+merge%22) are the history.",
    );
    expect(issue(w, 1)).toMatchObject({ state: "closed", reason: "completed", title: "Production, 2026-10-26 to 2026-11-02 (continued in #2)" });
    expect(lastReply(w)).toBe(
      "Continued in #2: a fresh production issue takes over every 7 days, with this one's state, so no thread grows long. Comment there from now on.",
    );

    // The fresh one waits its own seven days.
    ok(run(w, "workflow_run"));
    expect(openIssues(w).map((i) => i.number)).toEqual([2]);
    expect(issue(w, 2).comments).toEqual([]);
  });

  it("still carries out a command left on the issue it took over from, once, and answers on the open one", () => {
    const w = started();
    edit(w, (s) => {
      const first = s.issues.find((i) => i.number === 1);
      if (first !== undefined) first.createdAt = "2026-10-20T09:00:00Z";
    });
    ok(run(w, "workflow_run"));
    expect(openIssues(w).map((i) => i.number)).toEqual([2]);
    // comment() writes on #1, the closed one.
    const id = comment(w, "/promote");
    ok(run(w, "issue_comment", { COMMENT_ISSUE: "1" }));
    expect(reactions(w, id)).toEqual(["+1"]);
    expect(openPrs(w).map((p) => p.number)).toEqual([3]);
    expect(issue(w, 2).comments.at(-1)?.body).toContain(`Opened #3 (@maintainer): 2 commit(s) of \`_staging\` up to \`${short(w.sha.c3, 12)}\``);
    expect(marker(issue(w, 2))).toBe(`last=${id} reported=-`);
    ok(run(w, "issue_comment", { COMMENT_ISSUE: "1" }));
    expect(reactions(w, id)).toEqual(["+1"]);
    expect(openPrs(w).map((p) => p.number)).toEqual([3]);
  });
});

describe("a green CI run on main", () => {
  it("only brings the queue up to date, in the body: the title stays, so the timeline gets no retitle a commit", () => {
    const w = started();
    const before = production(w);
    expect(site(issue(w, 1), "Production")).toMatch(/\| 2 commit\(s\) \|$/u);
    commit(w, "c4", { "app.txt": "four\n" });
    const r = ok(run(w, "workflow_run"));
    expect(r.output).not.toContain("promoted=true");
    expect(production(w)).toBe(before);
    expect(gh(w).prs).toEqual([]);
    expect(site(issue(w, 1), "Production")).toMatch(/\| 3 commit\(s\) \|$/u);
    expect(issue(w, 1).title).toBe("Production: commits on main are not live yet");
  });

  it("refuses a scheduled run, or any event it does not know: the daily promotion runs off super's own schedule", () => {
    const w = world();
    for (const event of ["schedule", "push"]) {
      const r = run(w, event);
      expect(r.status).not.toBe(0);
      expect(r.text).toContain(`does not handle the ${event} event: production follows a passing super run`);
    }
    expect(gh(w).issues).toEqual([]);
  });
});

describe("the daily promotion", () => {
  it("merges the commit a passing super run on staging tested, at once, with no second super run, and starts the deploy", () => {
    const w = started();
    stagingRun(w, w.sha.c3 as string, 501);
    edit(w, (s) => {
      s.tokens = [];
    });
    const r = ok(run(w, "workflow_run", { GH_TOKEN: "actions", PROMOTE_TOKEN: "bot" }));
    expect(r.output).toContain("promoted=true");
    const p = pr(w, 2);
    expect(p).toMatchObject({ base: "_production", state: "closed", merged: true, labels: [LABEL, "human"], assignees: PEOPLE });
    expect(p.body).toContain("The daily promotion: the super run on `_staging` passed every gating job on this commit ([run](https://github.com/acme/game/actions/runs/501)), so this merges at once");
    expect(p.body).toContain("- Started by: the daily promotion\n");
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
    expect(git(w.origin, "for-each-ref", "refs/heads/promote")).toBe("");
    expect(lastReply(w)).toContain(
      `Merged to production in #2, the daily promotion: the super run on \`_staging\` passed every gating job on \`${short(w.sha.c3, 12)}\` ([run](https://github.com/acme/game/actions/runs/501)). 2 commit(s), catalog v0.2.0b; the deploy follows.`,
    );
    expect(daily(issue(w, 1))).toBe("501");
    expect(issue(w, 1).title).toBe("Production: everything on main is live");
    // The Actions token's pull request starts no workflow.
    const calls = (token: string): string[] =>
      gh(w).tokens.filter((c) => c.startsWith(`${token} `)).map((c) => c.slice(token.length + 1));
    expect(calls("actions")).toContain("pr create");
    expect(calls("bot")).toEqual(["pr merge", "api DELETE"]);
  });

  it("acts on each passing run once, so a /cancel or a newer commit never brings it back", () => {
    const w = started();
    stagingRun(w, w.sha.c2 as string, 501);
    ok(run(w, "workflow_run"));
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c2 as string));
    commit(w, "c4", { "app.txt": "four\n" });
    const r = ok(run(w, "workflow_run"));
    expect(r.output).not.toContain("promoted=true");
    expect(gh(w).prs).toHaveLength(1);
    stagingRun(w, w.sha.c4 as string, 502);
    // Past the rate cap, which the first promotion started.
    expect(ok(run(w, "workflow_run", later(1440))).output).toContain("promoted=true");
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c4 as string));
    expect(daily(issue(w, 1))).toBe("502");
  });

  it("#6016 promotes a passing gating run on its own, and never reads a report-only run as a pass", () => {
    const w = started();
    // A report-only run passes whatever its jobs found, and tested no gating job.
    stagingRun(w, w.sha.c3 as string, 501, "success", "super (report-only)");
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(gh(w).prs).toEqual([]);
    stagingRun(w, w.sha.c3 as string, 502);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
    expect(daily(issue(w, 1))).toBe("502");
    // A run from before the halves ("super") and one of both halves read as gating runs too.
    for (const displayTitle of ["super", "super (both)"]) {
      const old = started();
      stagingRun(old, old.sha.c3 as string, 501, "success", displayTitle);
      expect(ok(run(old, "workflow_run")).output).toContain("promoted=true");
    }
  });

  it("#6016 promotes two passing runs inside PROMOTE_EVERY_MINUTES once, and the newer once the cap has passed", () => {
    const w = started();
    stagingRun(w, w.sha.c2 as string, 501);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
    commit(w, "c4", { "app.txt": "four\n" });
    stagingRun(w, w.sha.c4 as string, 502);
    for (const minutes of [0, 360, 1439]) {
      const r = ok(run(w, "workflow_run", later(minutes)));
      expect(r.output).not.toContain("promoted=true");
      expect(r.text).toContain(`production moved ${minutes} minute(s) ago, so it is promoted once that is 1440.`);
    }
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c2 as string));
    expect(gh(w).prs).toHaveLength(1);
    expect(daily(issue(w, 1))).toBe("501");
    expect(ok(run(w, "workflow_run", later(1440))).output).toContain("promoted=true");
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c4 as string));
    expect(daily(issue(w, 1))).toBe("502");
  });

  it("#6016 takes its cap from PROMOTE_EVERY_MINUTES, which is never under a day, so production moves by itself at most once every 24 hours", () => {
    const w = started();
    stagingRun(w, w.sha.c2 as string, 501);
    ok(run(w, "workflow_run"));
    commit(w, "c4", { "app.txt": "four\n" });
    stagingRun(w, w.sha.c4 as string, 502);
    expect(ok(run(w, "workflow_run", { ...later(2000), PROMOTE_EVERY_MINUTES: "2000" })).output).toContain("promoted=true");
    const r = run(w, "workflow_run", { PROMOTE_EVERY_MINUTES: "1439" });
    expect(r.status).toBe(1);
    expect(r.text).toContain("PROMOTE_EVERY_MINUTES is 1439: it must be a day (1440) or more");
  });

  it("holds only production's own moves to one in 24 hours: /promote, /skip-super and a manual run go at once", () => {
    // Production moved by itself at NOW; a newer passing run waits, and each way of asking does not.
    const moved = (): World => {
      const w = started();
      stagingRun(w, w.sha.c2 as string, 501);
      expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
      commit(w, "c4", { "app.txt": "four\n" });
      stagingRun(w, w.sha.c4 as string, 502);
      expect(ok(run(w, "workflow_run", later(60))).output).not.toContain("promoted=true");
      expect(tree(w, "_production")).toBe(tree(w, w.sha.c2 as string));
      return w;
    };
    const asked = moved();
    comment(asked, "/promote");
    ok(run(asked, "issue_comment", later(60)));
    superRun(asked, asked.sha.c4 as string, "success");
    // The merge is dated when it is made, 90 minutes on, as GitHub dates it.
    const merged = new Date((NOW + 90 * 60) * 1000).toISOString();
    expect(ok(run(asked, "workflow_run", { ...later(90), GIT_AUTHOR_DATE: merged, GIT_COMMITTER_DATE: merged })).output).toContain("promoted=true");
    expect(tree(asked, "_production")).toBe(tree(asked, asked.sha.c4 as string));

    const skipped = moved();
    comment(skipped, "/skip-super sign-in is down");
    expect(ok(run(skipped, "issue_comment", later(60))).output).toContain("promoted=true");
    expect(tree(skipped, "_production")).toBe(tree(skipped, skipped.sha.c4 as string));

    const manual = moved();
    ok(run(manual, "workflow_dispatch", { ...later(60), ACTOR: "maintainer" }));
    superRun(manual, manual.sha.c4 as string, "success");
    expect(ok(run(manual, "workflow_run", later(90))).output).toContain("promoted=true");
    expect(tree(manual, "_production")).toBe(tree(manual, manual.sha.c4 as string));

    // The 24 hours count from production's last move of any kind, the one asked for included.
    commit(asked, "c5", { "app.txt": "five\n" });
    stagingRun(asked, asked.sha.c5 as string, 503);
    expect(ok(run(asked, "workflow_run", later(1500))).output).not.toContain("promoted=true");
    expect(ok(run(asked, "workflow_run", later(90 + 1440))).output).toContain("promoted=true");
  });

  it("ignores a red run on staging, and a passing one on a commit production already has", () => {
    const w = started();
    stagingRun(w, w.sha.c3 as string, 501, "failure");
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(gh(w).prs).toEqual([]);
    stagingRun(w, w.sha.c1 as string, 502);
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(gh(w).prs).toEqual([]);
    expect(daily(issue(w, 1))).toBe("502");
  });

  it("says nothing of a passing run on a commit production already has, even one whose CI has aged out", () => {
    const w = started();
    const said = issue(w, 1).comments.length;
    // The newest passing run may be days old, its commit's CI runs gone from the list.
    edit(w, (s) => {
      s.green = s.green.filter((sha) => sha !== w.sha.c1);
    });
    stagingRun(w, w.sha.c1 as string, 501);
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(gh(w).prs).toEqual([]);
    expect(issue(w, 1).comments).toHaveLength(said);
    expect(daily(issue(w, 1))).toBe("501");
  });

  it("says why when the commit it tested has not passed CI, and moves nothing", () => {
    const w = started();
    // On staging by hand: promote-staging.yml never moves it to a commit whose CI did not pass.
    const red = commit(w, "c4", { "app.txt": "four\n" }, false, "change c4", true);
    stagingRun(w, red, 501);
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(gh(w).prs).toEqual([]);
    expect(lastReply(w)).toBe(`The super run on \`_staging\` passed on \`${short(red, 12)}\` ([run](https://github.com/acme/game/actions/runs/501)), but it is not promoted: \`${short(red, 12)}\` has no passing push-to-main CI run.`);
  });

  it("#6039 asks only for a green push-to-main run, though staging also takes a merge-queue build", () => {
    // promote-staging.sh's green() takes a commit whose queue build passed; production does not.
    const script = readFileSync(SCRIPT, "utf8");
    expect(script).not.toContain("merge_group");
    const asks = script.match(/gh run list --workflow ci\.yml[^\n]*/gu) ?? [];
    expect(asks).toHaveLength(3);
    for (const ask of asks) expect(ask).toContain("--branch main --event push");
    expect(readFileSync(join(ROOT, "scripts/promote-staging.sh"), "utf8")).toContain("--event merge_group");
  });

  it("merges an open /promote of the same commit, leaves one of a newer commit to its own run, and supersedes an older one", () => {
    const same = promoted();
    stagingRun(same, same.sha.c3 as string, 501);
    expect(ok(run(same, "workflow_run")).output).toContain("promoted=true");
    expect(pr(same, 2).merged).toBe(true);

    const newer = promoted();
    stagingRun(newer, newer.sha.c2 as string, 501);
    expect(ok(run(newer, "workflow_run")).output).not.toContain("promoted=true");
    expect(pr(newer, 2).state).toBe("open");
    expect(daily(issue(newer, 1))).toBe("501");

    const older = started();
    ok(say(older, `/promote ${short(older.sha.c2, 12)}`).run);
    stagingRun(older, older.sha.c3 as string, 501);
    expect(ok(run(older, "workflow_run")).output).toContain("promoted=true");
    expect(pr(older, 2)).toMatchObject({ state: "closed", merged: false });
    expect(pr(older, 3)).toMatchObject({ merged: true });
    expect(tree(older, "_production")).toBe(tree(older, older.sha.c3 as string));
  });

  it("takes over an issue from before it, whose state line has no `daily`", () => {
    const w = started();
    edit(w, (s) => {
      const first = s.issues[0];
      if (first !== undefined) first.body = first.body.replace(/ daily=[0-9-]+/u, "");
    });
    stagingRun(w, w.sha.c3 as string, 501);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
    expect(daily(issue(w, 1))).toBe("501");
  });
});

describe("/promote", () => {
  it("opens a pull request of staging's commit into production, which the super run tests, and merges nothing yet", () => {
    const w = started();
    const before = production(w);
    const { id, run: r } = say(w, "/promote");
    expect(ok(r).output).not.toContain("promoted=true");
    const p = pr(w, 2);
    expect(p).toMatchObject({ base: "_production", state: "open", merged: false, labels: [LABEL, "human"], assignees: PEOPLE });
    expect(p.head).toMatch(/^promote\/\d{8}-[0-9a-f]{7}$/u);
    expect(head(w, p)).toBe(w.sha.c3);
    expect(p.title).toBe(`Promote main to production: 2 commit(s) up to ${short(w.sha.c3)}`);
    expect(p.body).toContain("The daily super run (`super.yml`) tests this pull request.");
    expect(p.body).toContain("- Catalog: v0.2.0b\n");
    expect(p.body).toContain("- Started by: /promote from @maintainer\n");
    expect(p.body).toContain("- Production issue: #1\n");
    expect(p.body).toMatch(/~~~\n[0-9a-f]{7} change c3\n[0-9a-f]{7} change c2\n~~~/u);
    expect(production(w)).toBe(before);
    expect(reactions(w, id)).toEqual(["+1"]);
    expect(lastReply(w)).toContain(`Opened #2 (@maintainer): 2 commit(s) of \`_staging\` up to \`${short(w.sha.c3, 12)}\``);
    expect(issue(w, 1).title).toBe(`Production: the super run is testing ${short(w.sha.c3)} (#2)`);
    expect(issue(w, 1).body).toContain(`**Next for production:** #2 moves it up to \`${short(w.sha.c3, 12)}\` once the full test run (super) passes on it.`);
  });

  it("promotes the commit named, and /fast-forward says the same", () => {
    const w = started();
    ok(say(w, `/promote ${short(w.sha.c2, 9)}`).run);
    expect(head(w, pr(w, 2))).toBe(w.sha.c2);

    const other = started();
    ok(say(other, "/fast-forward").run);
    expect(head(other, pr(other, 2))).toBe(other.sha.c3);
  });

  it("refuses, with a 😕 and the reason, a commit that is not on staging, has not passed CI or is not a commit", () => {
    const w = started();
    const ahead = commit(w, "c4", { "app.txt": "four\n" }, true, "change c4", false);
    let { id } = say(w, `/promote ${short(ahead, 12)}`);
    expect(reactions(w, id)).toEqual(["confused"]);
    expect(lastReply(w)).toBe(
      `\`${short(ahead, 12)}\` is not on \`_staging\` yet: promote-staging.yml moves it to main's newest green commit every six hours (Actions -> promote staging -> Run workflow does it now).`,
    );

    // On staging by hand: promote-staging.yml never moves it to a commit whose CI did not pass.
    const red = commit(w, "c5", { "app.txt": "five\n" }, false, "change c5", true);
    ({ id } = say(w, `/promote ${short(red, 12)}`));
    expect(reactions(w, id)).toEqual(["confused"]);
    expect(lastReply(w)).toBe(`\`${short(red, 12)}\` has no passing push-to-main CI run.`);

    git(w.work, "checkout", "-q", "-b", "side");
    writeFileSync(join(w.work, "side.txt"), "x\n");
    git(w.work, "add", "-A");
    git(w.work, "commit", "-q", "-m", "side");
    git(w.work, "push", "-q", "origin", "side");
    const side = git(w.work, "rev-parse", "HEAD");
    ({ id } = say(w, `/promote ${short(side, 12)}`));
    expect(reactions(w, id)).toEqual(["confused"]);
    expect(lastReply(w)).toMatch(new RegExp(`^\`${short(side, 12)}\` is not on \`_staging\` yet`, "u"));

    ({ id } = say(w, "/promote abcdef1234"));
    expect(reactions(w, id)).toEqual(["confused"]);
    expect(lastReply(w)).toBe("`abcdef1234` is not a commit.");
    expect(gh(w).prs).toEqual([]);
  });

  it("says there is nothing to merge when production has the commit already", () => {
    const w = started();
    ok(say(w, `/promote ${short(w.sha.c1, 12)}`).run);
    expect(lastReply(w)).toBe(`Nothing to merge: \`_production\` already has \`${short(w.sha.c1, 12)}\`.`);
    expect(gh(w).prs).toEqual([]);
  });

  it("keeps the open pull request for the same commit, and closes it as superseded for a newer one", () => {
    const w = promoted();
    ok(say(w, "/promote").run);
    expect(gh(w).prs).toHaveLength(1);
    expect(lastReply(w)).toBe(`#2 already promotes \`${short(w.sha.c3, 12)}\`; the super run is on it.`);

    const old = pr(w, 2).head;
    commit(w, "c4", { "app.txt": "four\n" });
    ok(say(w, "/promote").run);
    expect(pr(w, 2)).toMatchObject({ state: "closed", merged: false });
    expect(pr(w, 2).comments).toEqual([`Superseded by the promotion of \`${short(w.sha.c4, 12)}\`, a newer commit of _staging.`]);
    expect(git(w.origin, "for-each-ref", `refs/heads/${old}`)).toBe("");
    expect(openPrs(w).map((p) => p.number)).toEqual([3]);
    expect(head(w, pr(w, 3))).toBe(w.sha.c4);
  });
});

describe("the super run", () => {
  it("merges the pull request once its run on the head commit passed, says so, and starts the deploy", () => {
    const w = promoted();
    superRun(w, w.sha.c3 as string, "success");
    const r = ok(run(w, "workflow_run"));
    expect(r.output).toContain("promoted=true");
    expect(pr(w, 2)).toMatchObject({ state: "closed", merged: true });
    // Production holds main's files, through a merge commit, and the promote branch is gone.
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
    expect(git(w.origin, "rev-list", "--parents", "-n1", "_production").split(" ")).toHaveLength(3);
    expect(git(w.origin, "for-each-ref", "refs/heads/promote")).toBe("");
    expect(lastReply(w)).toContain(`Merged to production in #2: the super run passed every gating job on \`${short(w.sha.c3, 12)}\` ([run](https://github.com/acme/game/actions/runs/77)). 2 commit(s), catalog v0.2.0b`);
    expect(issue(w, 1)).toMatchObject({ state: "open", title: "Production: everything on main is live" });
    expect(gh(w).issues).toHaveLength(1);
  });

  it("waits while the run goes, and before it has started", () => {
    const w = promoted();
    ok(run(w, "workflow_run"));
    superRun(w, w.sha.c3 as string, null, 1, "in_progress");
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(pr(w, 2).state).toBe("open");
    expect(issue(w, 1).title).toBe(`Production: the super run is testing ${short(w.sha.c3)} (#2)`);
    expect(issue(w, 1).body).toContain("passes on it ([run](https://github.com/acme/game/actions/runs/77)). It then merges and deploys by itself.");
  });

  it("says once a run attempt that the run failed, leaves the pull request open, and merges after a re-run passes", () => {
    const w = promoted();
    const before = production(w);
    superRun(w, w.sha.c3 as string, "failure");
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(production(w)).toBe(before);
    expect(pr(w, 2).state).toBe("open");
    expect(lastReply(w)).toContain(`The super run ended \`failure\` on \`${short(w.sha.c3, 12)}\``);
    expect(lastReply(w)).toContain('the issue "CI: super run failed on a production candidate"');
    expect(issue(w, 1).title).toBe(`Production: the super run failed on ${short(w.sha.c3)} (#2)`);
    expect(marker(issue(w, 1))).toMatch(/reported=77\.1$/u);
    const said = issue(w, 1).comments.length;

    ok(run(w, "workflow_run"));
    expect(issue(w, 1).comments).toHaveLength(said);

    superRun(w, w.sha.c3 as string, "failure", 2);
    ok(run(w, "workflow_run"));
    expect(issue(w, 1).comments).toHaveLength(said + 1);

    superRun(w, w.sha.c3 as string, "success", 3);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
  });

  it("counts only the run on the pull request's head commit", () => {
    const w = promoted();
    superRun(w, w.sha.c2 as string, "success");
    ok(run(w, "workflow_run"));
    expect(pr(w, 2).state).toBe("open");
  });

  it("is made up by the next run of any kind when GitHub dropped its own wake-up", () => {
    const w = promoted();
    superRun(w, w.sha.c3 as string, "success");
    expect(ok(say(w, "thanks, all").run).output).toContain("promoted=true");
    expect(pr(w, 2).merged).toBe(true);
  });
});

describe("/skip-super", () => {
  it("merges the open pull request at once, without the super run, and records who, why and which commit", () => {
    const w = promoted();
    const { id, run: r } = say(w, "/skip-super the fuzz wave is red on a seed this does not touch", { login: "jgoetzmann", assoc: "OWNER" });
    expect(ok(r).output).toContain("promoted=true");
    expect(reactions(w, id)).toEqual(["+1"]);
    expect(pr(w, 2)).toMatchObject({ state: "closed", merged: true });
    expect(pr(w, 2).comments).toEqual(["@jgoetzmann merges this without the super run, the emergency way (`/skip-super`): the fuzz wave is red on a seed this does not touch"]);
    expect(lastReply(w)).toContain(
      `Merged #2 into production without the super run, at @jgoetzmann's word: the fuzz wave is red on a seed this does not touch (2 commit(s) up to \`${short(w.sha.c3, 12)}\``,
    );
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
    expect(issue(w, 1).title).toBe("Production: everything on main is live");
  });

  it("posts its note as the bot, so the pull request lock-conversations.yml locked still merges", () => {
    // #3240: the Actions token cannot comment on a pull request lock-conversations.yml locked.
    const w = promoted();
    edit(w, (s) => {
      const p = s.prs.find((x) => x.number === 2);
      if (p !== undefined) p.locked = true;
      s.tokens = [];
    });
    comment(w, "/skip-super notebooks is red on a change this does not touch");
    const r = ok(run(w, "issue_comment", { GH_TOKEN: "actions", PROMOTE_TOKEN: "bot" }));
    expect(r.output).toContain("promoted=true");
    expect(pr(w, 2)).toMatchObject({ state: "closed", merged: true });
    expect(pr(w, 2).comments).toEqual(["@maintainer merges this without the super run, the emergency way (`/skip-super`): notebooks is red on a change this does not touch"]);
    const calls = (token: string): string[] =>
      gh(w).tokens.filter((c) => c.startsWith(`${token} `)).map((c) => c.slice(token.length + 1));
    expect(calls("bot")).toEqual(["pr comment", "pr merge", "api DELETE"]);
  });

  it("with no pull request open, merges main's newest green commit through one", () => {
    const w = started();
    ok(say(w, "/skip-super sign-in is down").run);
    expect(gh(w).prs).toHaveLength(1);
    expect(pr(w, 2)).toMatchObject({ merged: true });
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
  });

  it("is refused without a reason", () => {
    const w = promoted();
    const { id } = say(w, "/skip-super");
    expect(reactions(w, id)).toEqual(["confused"]);
    expect(lastReply(w)).toContain("`/skip-super` needs a reason after it");
    expect(pr(w, 2).merged).toBe(false);
  });

  it("is the only way to create production when there is none", () => {
    const w = started();
    git(w.origin, "update-ref", "-d", "refs/heads/_production");
    ok(say(w, "/promote").run);
    expect(lastReply(w)).toContain("`_production` does not exist yet");
    expect(gh(w).prs).toEqual([]);
    expect(ok(say(w, "/skip-super first deploy").run).output).toContain("promoted=true");
    expect(production(w)).toBe(w.sha.c3);
    expect(gh(w).prs).toEqual([]);
    expect(lastReply(w)).toContain("Created `_production`");
  });
});

describe("/cancel", () => {
  it("closes the open pull request and its branch, and says when there is none", () => {
    const w = promoted();
    const branch = pr(w, 2).head;
    ok(say(w, "/cancel").run);
    expect(pr(w, 2)).toMatchObject({ state: "closed", merged: false, comments: ["Cancelled by @maintainer on #1."] });
    expect(git(w.origin, "for-each-ref", `refs/heads/${branch}`)).toBe("");
    expect(lastReply(w)).toBe("Closed #2, as @maintainer asked. Nothing merges.");
    expect(issue(w, 1).title).toBe("Production: commits on main are not live yet");

    ok(say(w, "/cancel").run);
    expect(lastReply(w)).toBe("No promotion pull request is open, so there is nothing to cancel.");
  });
});

describe("the commands", () => {
  it("are heard only from people with write access, and never from bots", () => {
    const w = started();
    for (const who of [{ assoc: "NONE", login: "passerby" }, { assoc: "CONTRIBUTOR", login: "drive-by" }, { type: "Bot", login: "some-bot" }]) {
      const { id, run: r } = say(w, "/promote", who);
      ok(r);
      expect(reactions(w, id)).toEqual(["confused"]);
    }
    expect(gh(w).prs).toEqual([]);
  });

  it("are read once, only at the start of a line, whatever their case", () => {
    const w = started();
    let { id } = say(w, "could someone /promote this later?");
    expect(reactions(w, id)).toEqual([]);
    expect(gh(w).prs).toEqual([]);
    ({ id } = say(w, "Looks good.\n  /PROMOTE"));
    expect(reactions(w, id)).toEqual(["+1"]);
    ok(run(w, "issue_comment"));
    expect(reactions(w, id)).toEqual(["+1"]);
    expect(gh(w).prs).toHaveLength(1);
  });

  it("answers /hold, /resume and /delay that there is nothing to hold: production follows the super run", () => {
    const w = started();
    for (const command of ["/hold", "/resume", "/delay 3h"]) {
      const { id } = say(w, command);
      expect(reactions(w, id)).toEqual(["confused"]);
      expect(lastReply(w)).toBe(
        "There is nothing to hold, resume or delay: production follows the super run, promoting itself when the daily run on `_staging` passes, or a `/promote` here once its own run passes. `/cancel` closes an open promotion pull request.",
      );
    }
    expect(gh(w).prs).toEqual([]);
  });
});

describe("by hand", () => {
  it("opens the pull request for the commit given, or main's newest green one, and leaves it to the super run", () => {
    const w = started();
    const r = ok(run(w, "workflow_dispatch", { INPUT_SHA: w.sha.c2 as string, ACTOR: "jgoetzmann" }));
    expect(r.output).not.toContain("promoted=true");
    expect(head(w, pr(w, 2))).toBe(w.sha.c2);
    expect(pr(w, 2).body).toContain("- Started by: a manual run by @jgoetzmann\n");
    expect(lastReply(w)).toContain("Opened #2 (by hand, @jgoetzmann)");
  });

  it("merges at once with a skip_super_reason, and records it and who ran it", () => {
    const w = started();
    const r = ok(run(w, "workflow_dispatch", { INPUT_SKIP_REASON: "a sign-in hotfix", ACTOR: "jgoetzmann" }));
    expect(r.output).toContain("promoted=true");
    expect(pr(w, 2).merged).toBe(true);
    expect(lastReply(w)).toContain("without the super run, at @jgoetzmann's word: a sign-in hotfix");
  });

  it("never moves production backwards: a commit it already has is a no-op", () => {
    const w = started();
    const r = ok(run(w, "workflow_dispatch", { INPUT_SHA: w.sha.c1 as string }));
    expect(r.text).toContain("nothing to merge");
    expect(gh(w).prs).toEqual([]);
  });

  it("fails with the reason for a commit it refuses", () => {
    const w = started();
    const red = commit(w, "c4", { "app.txt": "four\n" }, false);
    const r = run(w, "workflow_dispatch", { INPUT_SHA: red });
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("is not on `_staging` yet");
  });

  it("is in the workflow, with redeploy for deploying production as it is", () => {
    expect(WORKFLOW).toMatch(/^ {6}sha:\n/mu);
    expect(WORKFLOW).toMatch(/^ {6}skip_super_reason:\n/mu);
    expect(WORKFLOW).toMatch(/^ {6}redeploy:\n/mu);
    expect(WORKFLOW).toContain("          INPUT_SKIP_REASON: ${{ inputs.skip_super_reason }}\n");
    expect(WORKFLOW).toContain("          ACTOR: ${{ github.actor }}\n");
  });
});

describe("the queue in the issue", () => {
  /** The body's queue table. */
  const rows = (i: Issue): string[] => {
    const start = i.body.indexOf("| Pull request |");
    if (start === -1) return [];
    const table = i.body.slice(start).split("\n\n")[0] ?? "";
    return table.split("\n").slice(2);
  };

  it("lists what main has that production does not, newest first, with where each stands on staging and on production", () => {
    const w = world();
    const four = commit(w, "c4", { "app.txt": "four\n" }, false, "Patch: four | more (#14)");
    edit(w, (s) => s.failed.push(four));
    // A pull request merged with a merge commit, its title on the body's first line.
    git(w.work, "checkout", "-q", "-b", "side");
    writeFileSync(join(w.work, "side.txt"), "x\n");
    git(w.work, "add", "-A");
    git(w.work, "commit", "-q", "-m", "side work");
    git(w.work, "checkout", "-q", "main");
    git(w.work, "merge", "-q", "--no-ff", "side", "-m", "Merge pull request #15 from acme/side", "-m", "Patch: the side quest");
    git(w.work, "push", "-q", "origin", "main");
    const merged = git(w.work, "rev-parse", "HEAD");
    w.sha.c5 = merged;
    edit(w, (s) => s.running.push(merged));
    // Staging serves c2; its newer deploy of c3 failed, so c3 is still on its way.
    deployStaging(w, w.sha.c2 as string);
    deployStaging(w, w.sha.c3 as string, "failure");
    ok(run(w, "workflow_run"));
    const body = issue(w, 1).body;
    expect(body).toContain("### Where things are\n\n| Site | Serves `main` up to | Not there yet |\n| --- | --- | --- |\n");
    expect(site(issue(w, 1), "Production")).toBe(`| **Production**, jackioh.com | \`${short(w.sha.c1)}\` | 4 commit(s) |`);
    expect(site(issue(w, 1), "Staging")).toBe(`| **Staging**, staging.jackioh.com | \`${short(w.sha.c2)}\` | 3 commit(s) |`);
    expect(body).toContain("### Not on production yet\n\nNewest first. ✅ live there");
    expect(body).toContain("| Pull request | Staging | Production |");
    expect(rows(issue(w, 1))).toEqual([
      "| #15 Patch: the side quest | ⏳ checks running | ⏳ checks running |",
      "| #14 Patch: four \\| more | ❌ checks failed | ❌ checks failed |",
      `| \`${short(w.sha.c3)}\` change c3 | 🚚 deploying | 🚚 next promotion |`,
      `| \`${short(w.sha.c2)}\` change c2 | ✅ live | 🚚 next promotion |`,
    ]);
  });

  it("says a commit whose own run a newer push cancelled waits for checks, and a newer green commit takes it along", () => {
    const w = world();
    const four = commit(w, "c4", { "app.txt": "four\n" }, false);
    deployStaging(w, w.sha.c3 as string);
    ok(run(w, "workflow_run"));
    expect(rows(issue(w, 1))[0]).toBe(`| \`${short(four)}\` change c4 | ⏳ waits for checks | ⏳ waits for checks |`);
    commit(w, "c5", { "app.txt": "five\n" });
    ok(run(w, "workflow_run"));
    expect(rows(issue(w, 1)).slice(0, 2)).toEqual([
      `| \`${short(w.sha.c5)}\` change c5 | 🚚 deploying | 🚚 next promotion |`,
      `| \`${short(four)}\` change c4 | 🚚 deploying | 🚚 next promotion |`,
    ]);
  });

  it("says when staging's deployments cannot be read, and still lists production's queue", () => {
    const w = world();
    edit(w, (s) => s.fail.push("api repos/acme/game/deployments"));
    ok(run(w, "workflow_run"));
    expect(site(issue(w, 1), "Staging")).toBe("| **Staging**, staging.jackioh.com | could not be read | |");
    expect(rows(issue(w, 1))).toEqual([
      `| \`${short(w.sha.c3)}\` change c3 | — | 🚚 next promotion |`,
      `| \`${short(w.sha.c2)}\` change c2 | — | 🚚 next promotion |`,
    ]);
  });

  it("marks what the open pull request carries, and says when everything is live", () => {
    const w = promoted();
    commit(w, "c4", { "app.txt": "four\n" });
    deployStaging(w, w.sha.c4 as string);
    ok(run(w, "workflow_run"));
    expect(rows(issue(w, 1)).map((row) => row.split(" | ").slice(1).join(" | "))).toEqual([
      "✅ live | 🚚 next promotion |",
      "✅ live | 🧪 being tested in #2 |",
      "✅ live | 🧪 being tested in #2 |",
    ]);
    ok(say(w, "/promote").run);
    superRun(w, w.sha.c4 as string, "success");
    ok(run(w, "workflow_run"));
    expect(rows(issue(w, 1))).toEqual([]);
    expect(site(issue(w, 1), "Production")).toBe(`| **Production**, jackioh.com | \`${short(w.sha.c4)}\` | nothing |`);
    expect(site(issue(w, 1), "Staging")).toBe(`| **Staging**, staging.jackioh.com | \`${short(w.sha.c4)}\` | nothing |`);
    expect(issue(w, 1).body).toContain("**Next for production:** nothing to do: everything on `main` is live.");
    expect(issue(w, 1).body).not.toContain("### Not on production yet");
  });
});

describe("a catalog bump", () => {
  it("waits for /promote and the super run like any other change, and is named in the pull request and on the issue", () => {
    const w = started();
    const bump = commit(w, "c4", { [PATCHES]: patches("v0.2.0a", "v0.2.0b", "v0.2.1"), "app.txt": "four\n" });
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(gh(w).prs).toEqual([]);
    ok(say(w, "/promote").run);
    expect(pr(w, 2).body).toContain("- Catalog: v0.2.1\n");
    superRun(w, bump, "success");
    ok(run(w, "workflow_run"));
    expect(tree(w, "_production")).toBe(tree(w, bump));
    expect(lastReply(w)).toContain(", catalog v0.2.1;");
    expect(readFileSync(SCRIPT, "utf8")).not.toContain("render.yaml");
  });

  it("is wired to the deploy through the job's output, which `redeploy` can force", () => {
    expect(WORKFLOW).toMatch(/^ {4}outputs:\n {6}promoted: \$\{\{ steps\.promote\.outputs\.promoted \}\}$/mu);
    expect(WORKFLOW).toMatch(/^ {6}- name: promote production and keep its issue\n {8}id: promote$/mu);
    expect(WORKFLOW).toContain("needs: promote");
    expect(WORKFLOW).toContain("needs.promote.outputs.promoted == 'true'");
    expect(WORKFLOW).toMatch(/github\.event_name == 'workflow_dispatch' && inputs\.redeploy/u);
  });

  it("deploys the Worker and the server's container together, then waits for the server to report the commit", () => {
    // `--env=""` names the top level, production, which wrangler otherwise warns is left implicit.
    expect(WORKFLOW).toContain(
      'pnpm --dir apps/edge exec wrangler deploy --config ../../wrangler.jsonc --env="" ${DEV_TOTALS_URL:+--var "DEV_TOTALS_URL:$DEV_TOTALS_URL"} --var "DEPLOYED_COMMIT:$sha"',
    );
    expect(WORKFLOW).not.toContain("--containers-rollout");
    expect(WORKFLOW).toMatch(/uses: \.\/\.github\/actions\/poll-live\n {8}with:\n {10}site: \$\{\{ env\.SITE \}\}\n {10}commit: \$\{\{ steps\.deploy\.outputs\.sha \}\}\n/u);
  });
});

describe("the hold after a deploy rolled back (#6018)", () => {
  const HOLD = "CI: production deploy rolled back";
  /** The issue scripts/deploy-rollback.sh opens after a rollback, #50. */
  const rolledBack = (w: World, title = HOLD): void =>
    edit(w, (s) => {
      s.issues.push({ number: 50, title, body: "", labels: ["human", "architecture", "priority:high"], state: "open", reason: "", comments: [] });
    });
  const closeHold = (w: World): void =>
    edit(w, (s) => {
      const hold = s.issues.find((i) => i.number === 50);
      if (hold !== undefined) hold.state = "closed";
    });

  it("holds the daily promotion while the issue is open, and promotes the run it held once a person closes it", () => {
    const w = started();
    rolledBack(w);
    stagingRun(w, w.sha.c3 as string, 501);
    const r = ok(run(w, "workflow_run"));
    expect(r.output).not.toContain("promoted=true");
    expect(r.text).toContain("Production is held: #50 says its last deploy rolled back");
    expect(gh(w).prs).toEqual([]);
    expect(daily(issue(w, 1))).toBe("-");
    closeHold(w);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
    expect(tree(w, "_production")).toBe(tree(w, w.sha.c3 as string));
    expect(daily(issue(w, 1))).toBe("501");
  });

  it("refuses /promote, /skip-super and a manual run while held, saying why", () => {
    const w = started();
    rolledBack(w);
    const promote = say(w, "/promote");
    ok(promote.run);
    expect(reactions(w, promote.id)).toEqual(["confused"]);
    expect(lastReply(w)).toContain("Production is held: #50");
    const skip = say(w, "/skip-super the fix is urgent");
    ok(skip.run);
    expect(reactions(w, skip.id)).toEqual(["confused"]);
    expect(gh(w).prs).toEqual([]);
    const manual = run(w, "workflow_dispatch");
    expect(manual.status).toBe(1);
    expect(manual.text).toContain("Production is held: #50");
    expect(production(w)).toBe(w.sha.c1);
  });

  it("leaves a promotion whose super run passed unmerged while held, and merges it after", () => {
    const w = promoted();
    rolledBack(w);
    superRun(w, head(w, pr(w, 2)), "success");
    expect(ok(run(w, "workflow_run")).output).not.toContain("promoted=true");
    expect(pr(w, 2).state).toBe("open");
    closeHold(w);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
    expect(pr(w, 2).merged).toBe(true);
  });

  it("is held only by the issue of that exact title", () => {
    const w = started();
    rolledBack(w, `Re: ${HOLD}`);
    stagingRun(w, w.sha.c3 as string, 501);
    expect(ok(run(w, "workflow_run")).output).toContain("promoted=true");
  });

  it("lists in the promotion's pull request the migrations it carries, which are never rolled back by themselves", () => {
    // MIGRATIONS_DIR is the server's migrations; deploy-rollback.test.ts holds the two scripts to one.
    const w = world();
    commit(w, "c4", { "schema/0200_new.sql": "create table t ();\n" });
    const migrations = { MIGRATIONS_DIR: "schema" };
    ok(run(w, "workflow_run", migrations));
    comment(w, "/promote");
    ok(run(w, "issue_comment", migrations));
    expect(pr(w, 2).body).toContain(
      "- Migrations: schema/0200_new.sql. Migrations are forward-only, so if this deploy's live check fails it is not rolled back by itself: a person decides (scripts/deploy-rollback.sh).\n",
    );
    const plain = promoted();
    expect(pr(plain, 2).body).not.toContain("- Migrations:");
  });
});

describe("what stops it", () => {
  it("refuses to open a promotion into a production that carries something main does not", () => {
    const w = started();
    git(w.work, "fetch", "-q", "origin");
    git(w.work, "checkout", "-q", "-B", "hand", "origin/_production");
    writeFileSync(join(w.work, "hotfix.txt"), "by hand\n");
    git(w.work, "add", "-A");
    git(w.work, "commit", "-q", "-m", "a hand edit on production");
    git(w.work, "push", "-q", "origin", "hand:_production");
    const r = say(w, "/promote").run;
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("production has diverged");
    expect(gh(w).prs).toEqual([]);
  });

  it("retries a merge GitHub is not ready for, and fails with the pull request left open if it never is", () => {
    const w = promoted();
    superRun(w, w.sha.c3 as string, "success");
    edit(w, (s) => {
      s.failMerges = 3;
    });
    ok(run(w, "workflow_run"));
    expect(pr(w, 2).merged).toBe(true);

    const stuck = promoted();
    superRun(stuck, stuck.sha.c3 as string, "success");
    edit(stuck, (s) => {
      s.failMerges = 4;
    });
    const r = run(stuck, "workflow_run");
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("could not be merged into production");
    expect(pr(stuck, 2)).toMatchObject({ state: "open", merged: false });
  });

  it("moves production with PROMOTE_TOKEN, which may update workflows and start super, and keeps everything else on GH_TOKEN", () => {
    // GitHub refuses the Actions token a push changing .github/workflows, and its pull request starts
    // no workflow, so the branch's writes go as the bot; the issue and reads stay on the Actions token.
    const w = started();
    edit(w, (s) => {
      s.tokens = [];
    });
    const tokens = { GH_TOKEN: "actions", PROMOTE_TOKEN: "bot" };
    ok(run(w, "issue_comment", tokens));
    comment(w, "/promote");
    ok(run(w, "issue_comment", tokens));
    superRun(w, w.sha.c3 as string, "success");
    ok(run(w, "workflow_run", tokens));
    expect(pr(w, 2).merged).toBe(true);
    const calls = (token: string): string[] =>
      gh(w).tokens.filter((c) => c.startsWith(`${token} `)).map((c) => c.slice(token.length + 1));
    expect(calls("bot")).toEqual(["pr create", "pr merge", "api DELETE"]);
    expect(calls("actions")).toEqual(expect.arrayContaining(["pr list", "run list", "label create", "issue comment", "issue edit"]));
    expect(calls("actions").filter((c) => ["pr create", "pr merge", "pr close", "api DELETE"].includes(c))).toEqual([]);
  });

  it("waits, with the Actions token, while main has a workflow change that staging does not", () => {
    // GitHub refuses the workflow token a push whose .github/workflows differ from main's.
    const w = started();
    const red = commit(w, "c4", { ".github/workflows/new.yml": "on: push\n" }, false);
    const waited = ok(say(w, "/promote").run);
    expect(waited.text).toContain("::notice::Not promoting");
    expect(lastReply(w)).toContain("Ask again once `_staging` has main's change");
    expect(gh(w).prs).toEqual([]);
    expect(git(w.origin, "for-each-ref", "refs/heads/promote")).toBe("");

    const manual = run(w, "workflow_dispatch");
    expect(manual.status).not.toBe(0);
    expect(manual.text).toContain("Run this again once _staging has main's change");

    edit(w, (s) => {
      s.green.push(red);
      s.newestGreen = red;
    });
    stage(w, red);
    ok(say(w, "/promote").run);
    expect(head(w, pr(w, 2))).toBe(red);
  });

  it("does not wait with the bot's token, which may push workflow files", () => {
    const w = started();
    commit(w, "c4", { ".github/workflows/new.yml": "on: push\n" }, false);
    comment(w, "/promote");
    const r = ok(run(w, "issue_comment", { GH_TOKEN: "actions", PROMOTE_TOKEN: "bot" }));
    expect(r.text).not.toContain("Not promoting");
    expect(head(w, pr(w, 2))).toBe(w.sha.c3);
  });

  it("says in its error what GitHub said when it refuses a push", () => {
    const w = started();
    const hook = join(w.origin, "hooks", "pre-receive");
    writeFileSync(
      hook,
      "#!/bin/sh\nwhile read old new ref; do case $ref in refs/heads/promote/*) echo \"refusing to allow a GitHub App to create or update workflow\" >&2; exit 1;; esac; done\n",
    );
    chmodSync(hook, 0o755);
    const r = say(w, "/promote").run;
    expect(r.status).not.toBe(0);
    expect(r.text).toMatch(/::error::Could not push [0-9a-f]+:refs\/heads\/promote\/\S+: .*refusing to allow a GitHub App to create or update workflow.*BOT_GITHUB_TOKEN/u);
    expect(issue(w, 1).state).toBe("open");
  });

  it("names the command in its error when anything else fails", () => {
    const w = started();
    edit(w, (s) => {
      s.fail = ["label create"];
    });
    let r = say(w, "/promote").run;
    expect(r.status).not.toBe(0);
    expect(r.text).toMatch(/::error::scripts\/promote-production\.sh line \d+: `gh label create .*` failed \(exit 1\)/u);

    const other = started();
    edit(other, (s) => {
      s.fail = ["pr create"];
    });
    r = say(other, "/promote").run;
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("::error::`gh pr` failed (exit 1): HTTP 403: Resource not accessible by integration");
  });
});

describe("the workflow", () => {
  it("names the same label as the script, in the job's `if`, which cannot read env", () => {
    const script = readFileSync(SCRIPT, "utf8");
    expect(/: "\$\{RELEASE_LABEL:=([^}]+)\}"/u.exec(script)?.[1]).toBe(LABEL);
    expect(WORKFLOW).toContain(`contains(github.event.issue.labels.*.name, '${LABEL}')`);
  });

  it("has no schedule of its own, and wakes on green CI on main, on super runs passing on staging and on super runs on promotion pull requests", () => {
    expect(WORKFLOW).not.toMatch(/^ {2}schedule:/mu);
    expect(SUPER).toMatch(/^ {2}schedule:\n {4}- cron: /mu);
    expect(WORKFLOW).toContain(
      "startsWith(github.event.workflow_run.path, '.github/workflows/super.yml') && github.event.workflow_run.event != 'pull_request'\n            && github.event.workflow_run.head_branch == '_staging' && github.event.workflow_run.conclusion == 'success'",
    );
    expect(WORKFLOW).toMatch(/^ {2}workflow_run:\n {4}workflows: \[CI, super\]\n {4}types: \[completed\]\n {4}branches: \[main, _staging, "promote\/\*\*"\]\n/mu);
    expect(WORKFLOW).toContain("startsWith(github.event.workflow_run.path, '.github/workflows/super.yml') && github.event.workflow_run.event == 'pull_request'");
    // super.yml names each run for its half, and `workflow_run.name` is that name, never 'super' alone.
    expect(SUPER).toMatch(/^run-name: super \(/mu);
    expect(WORKFLOW).not.toContain("workflow_run.name == 'super'");
    expect(WORKFLOW).toContain("startsWith(github.event.workflow_run.head_branch, 'promote/')");
  });

  it("wakes for a comment only from someone with write access on the production issue, for its commands", () => {
    expect(WORKFLOW).toContain(`contains(fromJSON('["OWNER", "MEMBER", "COLLABORATOR"]'), github.event.comment.author_association)`);
    expect(WORKFLOW).toContain("github.event.comment.user.type != 'Bot'");
    expect(WORKFLOW).toContain("!github.event.issue.pull_request");
    for (const command of ["/promote", "/fast-forward", "/skip-super", "/cancel", "/hold", "/resume", "/delay"]) {
      expect(WORKFLOW).toContain(`contains(github.event.comment.body, '${command}')`);
    }
  });

  it("holds the concurrency group on the job, so a comment that wakes nothing never queues", () => {
    expect(WORKFLOW).not.toMatch(/^concurrency:/mu);
    expect(WORKFLOW).toMatch(/^ {4}concurrency:\n {6}group: promote-production\n {6}cancel-in-progress: false$/mu);
  });

  it("checks out, and moves production, with the bot's token, which has the workflow scope", () => {
    const token = "${{ secrets.BOT_GITHUB_TOKEN || github.token }}";
    expect(WORKFLOW).toContain(`          fetch-depth: 0\n          token: ${token}\n`);
    expect(WORKFLOW).toContain(`          GH_TOKEN: \${{ github.token }}\n          PROMOTE_TOKEN: ${token}\n`);
  });

  it("asks for the permissions the script uses, and no more", () => {
    expect(WORKFLOW).toMatch(
      /^permissions:\n {2}contents: write\n {2}actions: read\n {2}# [^\n]+\n {2}deployments: read\n {2}issues: write\n {2}pull-requests: write\n\n/mu,
    );
  });
});

describe("the super run as production's gate", () => {
  it("runs on every pull request into production", () => {
    expect(SUPER).toMatch(/^ {2}pull_request:\n {4}branches: \[_production\]\n/mu);
  });

  it("hands staging's red run to the night bot as high priority, since production waits for a run on staging that passes", () => {
    expect(SUPER).toContain('            if gh issue edit "$1" --repo "$REPO" --add-assignee "$BOT_LOGIN" --add-label "bot:build" \\\n              --add-label "priority:high" --add-label "difficulty:hard"; then\n              echo "handed #$1 to @$BOT_LOGIN, high priority"');
    expect(SUPER).toContain("STAGING_BRANCH: _staging");
    // #6011: the daily issue is staging's alone, never the default branch's or a side branch's.
    expect(SUPER).toContain('if [ "$candidate" = false ] && [ "$REF" = "$STAGING_BRANCH" ]; then\n            gate=true\n            TITLE=$DAILY_TITLE');
    expect(SUPER).toContain('            if [ "$candidate" = false ] && [ "$gate" = false ]; then\n              echo "a run on $REF: #$1 is not handed to @$BOT_LOGIN"');
  });

  it("runs the daily runs on staging: its schedule starts them there, and every other job skips on the schedule (#3275)", () => {
    // #6036: the guard is each job's first key; only the repository that deploys and promotes starts the daily runs.
    expect(SUPER).toMatch(/^ {2}daily:\n {4}# Only in the repository that deploys and promotes \(infra\/README\.md, The two owners\)\.\n {4}if: vars\.PIPELINE_OWNER == 'true' && \(github\.event_name == 'schedule'\)\n {4}name: start the daily runs on staging\n/mu);
    // #6016: the report-only half every day, the gating half only on a commit no gating run has
    // tested or is testing (each move of staging starts one); a commit a run tested is not run again.
    expect(SUPER).toContain("          elif gh workflow run super.yml --ref _staging -f halves=gating; then\n");
    expect(SUPER).toContain("            gh workflow run super.yml --ref _staging -f halves=report-only\n");
    expect(SUPER).toContain('if [ "$(ran "$REPORT_ONLY_RUN")" != 0 ]; then');
    expect(SUPER).toContain('if [ "$whole" = true ] || [ "$(ran "$GATING_RUN")" != 0 ]; then');
    expect(SUPER).toContain('--commit "$sha" --limit 20');
    expect(SUPER).toContain('select(.status != "completed" or (.conclusion != "cancelled" and .conclusion != "skipped"))] | length');
    expect(SUPER).toMatch(/^ {4}permissions:\n {6}actions: write\n/mu);
    const jobs = SUPER.slice(SUPER.indexOf("\njobs:\n"));
    const blocks = jobs.split(/^ {2}(?=[a-z0-9-]+:$)/mu).slice(1);
    expect(blocks.length).toBeGreaterThan(10);
    for (const block of blocks) {
      const name = block.slice(0, block.indexOf(":"));
      if (name === "daily") continue;
      // The job's own condition, inside the owner's guard (#6036), or the jobs it needs.
      const own = /^ {4}if: .*? && \((.*)\)(?: \}\})?$/mu.exec(block)?.[1] ?? "";
      expect(
        /^ {4}needs: /mu.test(block) || own.includes("github.event_name != 'schedule'") || own.includes("github.event_name == 'workflow_dispatch'"),
        `${name} skips on the schedule`,
      ).toBe(true);
    }
    expect(SUPER).toContain("    if: ${{ vars.PIPELINE_OWNER == 'true' && (!cancelled() && github.event_name != 'schedule') }}");
  });

  // #6016: two halves, one command.
  it("runs both halves by default, either alone on request, and names each run for the halves it ran", () => {
    expect(SUPER).toMatch(
      /^ {2}workflow_dispatch:\n {4}inputs:\n {6}halves:\n {8}description: [^\n]+\n {8}type: choice\n {8}options: \[both, gating, report-only\]\n {8}default: both\n/mu,
    );
    expect(SUPER).toContain("run-name: super (${{ inputs.halves || (github.event_name == 'schedule' && 'daily') || 'gating' }})\n");
    expect(SUPER).toContain("group: super-${{ github.ref }}-${{ inputs.halves || github.event_name }}\n");
    // Both scripts leave out the run-name the report-only half gets.
    for (const script of [SCRIPT, join(ROOT, "scripts/promote-staging.sh")]) {
      expect(readFileSync(script, "utf8")).toContain(': "${REPORT_ONLY_RUN:=super (report-only)}"');
    }
    expect(readFileSync(join(ROOT, "scripts/promote-staging.sh"), "utf8")).toContain(': "${GATING_HALF:=halves=gating}"');
    // Each job runs in its half: a report-only one (continue-on-error) only on a dispatch that asked for
    // it, so never on a promotion pull request; a gating one unless only the report-only half was asked
    // for, by its own `if` or through the client build it needs.
    const jobs = SUPER.slice(SUPER.indexOf("\njobs:\n"));
    const blocks = jobs.split(/^ {2}(?=[a-z0-9-]+:$)/mu).slice(1);
    for (const block of blocks) {
      const name = block.slice(0, block.indexOf(":"));
      // `limits` reads the run's limits for both halves (#6079); `run-line` writes `report`'s line
      // (#6077), under the strict guard a job that writes carries, held below.
      if (["daily", "limits", "rust-build", "report", "run-line"].includes(name)) continue;
      // Every job opens with the owner's guard around its own condition (#6036): loose, since these
      // only test, so a copy may run them by hand or on a pull request.
      const guard = "(github.event_name == 'pull_request' || github.event_name == 'workflow_dispatch' || vars.PIPELINE_OWNER == 'true')";
      const condition = /^ {4}if: (.*)$/mu.exec(block)?.[1] ?? "";
      expect(condition === guard.slice(1, -1) || condition.startsWith(`${guard} && (`), name).toBe(true);
      if (/^ {4}continue-on-error: true\b/mu.test(block)) {
        const half = "github.event_name == 'workflow_dispatch' && inputs.halves != 'gating'";
        expect(condition, name).toBe(`${guard} && (${half})`);
      } else {
        expect(condition.includes("inputs.halves != 'report-only'") || /^ {4}needs: (\[[^\]]*)?wasm\b/mu.test(block), name).toBe(true);
      }
    }
    expect(SUPER).toMatch(/^ {2}rust-build:\n {4}# A pull request or by hand anywhere; [^\n]+\n {4}if: \(github\.event_name == 'pull_request' \|\| github\.event_name == 'workflow_dispatch' \|\| vars\.PIPELINE_OWNER == 'true'\) && \(github\.event_name != 'schedule'\)\n {4}name: release build\n/mu);
  });

  // #6077 step 4: the run's line goes to the data branch from a job of its own, after `report`, that
  // can only warn: the run's conclusion, which the freeze and the promotion read, is never its.
  it("appends the run's line to the data branch from a job that cannot turn the run red", () => {
    const jobs = SUPER.slice(SUPER.indexOf("\njobs:\n"));
    const block = jobs.split(/^ {2}(?=[a-z0-9-]+:$)/mu).find((b) => b.startsWith("run-line:")) ?? "";
    expect(block).toContain("    if: ${{ vars.PIPELINE_OWNER == 'true' && (!cancelled() && needs.report.outputs.line != '') }}\n");
    expect(block).toContain("    needs: report\n");
    expect(block).toMatch(/^ {4}permissions:\n {6}contents: write\n {4}steps:\n/mu);
    expect(block).not.toMatch(/^ {4}continue-on-error:/mu);
    const steps = block.split(/^ {6}- /mu).slice(1);
    expect(steps).toHaveLength(2);
    for (const step of steps) expect(step).toContain("        continue-on-error: true\n");
    expect(block).toContain('timeout "$WRITE_SECONDS" python3 .github/ci/pipeline_data.py lines "super/$month.jsonl"');
    expect(SUPER).toContain("      line: ${{ steps.line.outputs.line }}\n");
    expect(SUPER).toContain('            echo "line=$(head -n 1 "$RUN_LINE")" >> "$GITHUB_OUTPUT"\n');
  });

  // #6016: the cron's backstop, run as the step's own script against a stand-in for gh.
  describe("the schedule's `daily` job", () => {
    const DAILY_GH = String.raw`#!/usr/bin/env node
const fs = require("fs");
const path = require("path");
const cp = require("child_process");
const file = path.join(process.env.FAKE_GH_DIR, "state.json");
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
const at = (name) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : undefined);
const out = (data) => {
  const r = cp.spawnSync("jq", ["-r", at("--jq")], { input: JSON.stringify(data), encoding: "utf8" });
  if (r.status !== 0) { process.stderr.write(r.stderr); process.exit(1); }
  process.stdout.write(r.stdout);
};
if (argv[0] === "api" && argv[1] === "repos/acme/game/commits/_staging") out({ sha: "5".repeat(40) });
else if (argv[0] === "run" && argv[1] === "list") {
  if (at("--workflow") !== "super.yml" || at("--branch") !== "_staging" || at("--commit") !== "5".repeat(40)) { process.stderr.write("unexpected run list\n"); process.exit(2); }
  out(st.runs);
} else if (argv[0] === "workflow" && argv[1] === "run") {
  // A workflow file from before #6016 declares no input, and GitHub refuses a dispatch that names one.
  if (st.noHalves && at("-f") !== undefined) { process.stderr.write("HTTP 422: Unexpected inputs provided\n"); process.exit(1); }
  st.started.push(argv.slice(2).join(" "));
  fs.writeFileSync(file, JSON.stringify(st));
} else { process.stderr.write("fake gh: unsupported " + argv.join(" ") + "\n"); process.exit(2); }
`;
    type DailyRun = { status: string; conclusion: string | null; displayTitle: string };
    const block = SUPER.slice(SUPER.indexOf("\n  daily:\n"), SUPER.indexOf("\n  rust-build:\n"));
    const STEP = block
      .slice(block.indexOf("        run: |\n") + "        run: |\n".length)
      .split("\n")
      .map((line) => line.slice(10))
      .join("\n");
    const setting = (name: string): string => new RegExp(`^ {10}${name}: "([^"\\n]+)"$`, "mu").exec(block)?.[1] ?? "";
    const dirs: string[] = [];
    afterEach(() => {
      for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
    });
    const done = (displayTitle: string, conclusion = "success"): DailyRun => ({ status: "completed", conclusion, displayTitle });

    /** What the step starts on a staging commit with these runs; `noHalves` for a super.yml from before the input. */
    function daily(runs: DailyRun[], noHalves = false): string[] {
      const dir = mkdtempSync(join(tmpdir(), "super-daily-"));
      dirs.push(dir);
      mkdirSync(join(dir, "bin"));
      writeFileSync(join(dir, "bin/gh"), DAILY_GH);
      chmodSync(join(dir, "bin/gh"), 0o755);
      writeFileSync(join(dir, "state.json"), JSON.stringify({ runs, noHalves, started: [] }));
      writeFileSync(join(dir, "step.sh"), STEP);
      const r = spawnSync("bash", [join(dir, "step.sh")], {
        encoding: "utf8",
        env: {
          PATH: `${join(dir, "bin")}:${process.env.PATH ?? ""}`,
          FAKE_GH_DIR: dir,
          GH_REPO: "acme/game",
          GITHUB_STEP_SUMMARY: join(dir, "summary"),
          REPORT_ONLY_RUN: setting("REPORT_ONLY_RUN"),
          GATING_RUN: setting("GATING_RUN"),
        },
      });
      expect(r.status, r.stdout + r.stderr).toBe(0);
      return (JSON.parse(readFileSync(join(dir, "state.json"), "utf8")) as { started: string[] }).started;
    }
    const GATING_START = "super.yml --ref _staging -f halves=gating";
    const REPORT_START = "super.yml --ref _staging -f halves=report-only";

    it("starts the report-only half once a day, and the gating half only on a commit no gating run has tested or is testing", () => {
      expect(setting("REPORT_ONLY_RUN")).toBe("super (report-only)");
      expect(setting("GATING_RUN")).toBe("super (gating)");
      expect(daily([])).toEqual([GATING_START, REPORT_START]);
      // The move's own gating run, finished or under way, red included: no second run on the commit.
      expect(daily([done("super (gating)", "failure")])).toEqual([REPORT_START]);
      expect(daily([{ status: "in_progress", conclusion: null, displayTitle: "super (gating)" }])).toEqual([REPORT_START]);
      expect(daily([done("super (gating)"), done("super (report-only)")])).toEqual([]);
      // A run of both halves, as a person's `gh workflow run super.yml --ref _staging` starts, is each.
      expect(daily([done("super (both)")])).toEqual([]);
      // A cancelled run tested nothing.
      expect(daily([done("super (gating)", "cancelled")])).toEqual([GATING_START, REPORT_START]);
    });

    it("starts the whole run on a staging commit whose super.yml has no `halves` input, once", () => {
      expect(daily([], true)).toEqual(["super.yml --ref _staging"]);
      // That run is named for the workflow alone, and is both halves.
      expect(daily([{ status: "queued", conclusion: null, displayTitle: "super" }], true)).toEqual([]);
    });
  });

  it("holds the rate cap in the workflow equal to the script's, a day", () => {
    const cap = /: "\$\{PROMOTE_EVERY_MINUTES:=(\d+)\}"/u.exec(readFileSync(SCRIPT, "utf8"))?.[1];
    expect(cap).toBe("1440");
    expect(WORKFLOW).toContain(`          PROMOTE_EVERY_MINUTES: "${cap}"\n`);
  });

  it("hands a failed promotion or deploy to the night bot, never Squishy, and closes it when a deploy passes", () => {
    // The job opens with its owner's guard, as every guarded job does (#6036).
    expect(WORKFLOW).toMatch(
      /^ {2}report:\n {4}# Only in the repository that deploys and promotes [^\n]+\n {4}if: >-\n {6}vars\.PIPELINE_OWNER == 'true' && \([^\n]+\n(?: {6}[^\n]+\n)* {4}name: report\n {4}needs: \[promote, deploy\]\n/mu,
    );
    expect(WORKFLOW).toContain('PROMOTION_TITLE: "CI: production promotion failed"');
    expect(WORKFLOW).toContain("BOT_LOGIN: jgoetzmann-bot");
    expect(WORKFLOW).toContain('BOT_QUEUE: "bot:build"');
    expect(WORKFLOW).toContain('--add-assignee "$BOT_LOGIN" --add-label "$BOT_QUEUE"');
    // Squishy takes only what a person hands it (#3676).
    expect(WORKFLOW).not.toMatch(/squishy-squooby|squishy:build/u);
    expect(WORKFLOW).toContain('if [ "$DEPLOY" = success ]; then');
  });

  it("reports a promotion's red run under the title the script names, and hands it to the night bot first", () => {
    const script = readFileSync(SCRIPT, "utf8");
    const title = /: "\$\{SUPER_TITLE:=([^}]+)\}"/u.exec(script)?.[1];
    expect(title).toBe("CI: super run failed on a production candidate");
    expect(SUPER).toContain(`CANDIDATE_TITLE: "${title}"`);
    expect(SUPER).toContain('--add-label "priority:high" --add-label "difficulty:hard"');
    expect(SUPER).toContain('if [ "$EVENT" = pull_request ] && [ "$BASE" = _production ]; then');
  });
});

// super.yml's `report` step against a `gh` stand-in: one red staging is one issue, so one bot lane
// fixes it (two lanes once built the same fix, #4649 and #4629).
describe("super's report: one red staging, one issue", () => {
  const REPORT_GH = String.raw`#!/usr/bin/env node
const fs = require("fs");
const path = require("path");
const cp = require("child_process");
const file = path.join(process.env.FAKE_GH_DIR, "state.json");
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
const VALUE = new Set(["--repo", "--state", "--search", "--json", "--jq", "--title", "--body", "--body-file", "--add-assignee", "--reason", "--comment",
  "--workflow", "--branch", "--status", "--limit", "--event", "--commit", "--created", "--head"]);
const pos = [];
const flag = {};
const labels = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === "--add-label") labels.push(argv[++i]);
  else if (argv[i] === "--paginate") continue;
  else if (VALUE.has(argv[i])) flag[argv[i]] = argv[++i];
  else pos.push(argv[i]);
}
const save = () => fs.writeFileSync(file, JSON.stringify(st));
function out(data) {
  const r = cp.spawnSync("jq", ["-r", flag["--jq"]], { input: JSON.stringify(data), encoding: "utf8" });
  if (r.status !== 0) { process.stderr.write(r.stderr); process.exit(1); }
  process.stdout.write(r.stdout);
}
const issue = (n) => st.issues.find((i) => i.number === Number(n));
// A body given as text or as a file (--body-file), as gh takes either.
const given = () => (flag["--body-file"] === undefined ? flag["--body"] : fs.readFileSync(flag["--body-file"], "utf8"));
if (pos[0] === "api" && /\/compare\//.test(pos[1])) {
  // Oldest first, as GitHub's compare lists them.
  if (!st.compare || pos[1] !== "repos/acme/game/compare/" + st.compare.base + "...44439387f0000000000000000000000000000000") { process.stderr.write("HTTP 404\n"); process.exit(1); }
  out({ commits: st.compare.commits });
} else if (pos[0] === "api" && /\/actions\/jobs\/\d+\/logs$/.test(pos[1])) {
  // A job's log, as GitHub serves it (#6010): text, read only for a red job with no failures.json.
  const log = (st.logs || {})[/\/jobs\/(\d+)\//.exec(pos[1])[1]];
  if (log === undefined) { process.stderr.write("HTTP 410\n"); process.exit(1); }
  (st.logsRead = st.logsRead || []).push(pos[1]);
  save();
  process.stdout.write(log);
} else if (pos[0] === "api" && /\/actions\/jobs\/\d+$/.test(pos[1])) {
  out(st.jobs.find((j) => j.html_url.endsWith("/job/" + /\/jobs\/(\d+)$/.exec(pos[1])[1])));
} else if (pos[0] === "api") {
  out({ jobs: st.jobs });
} else if (pos[0] === "run" && pos[1] === "list" && flag["--workflow"] === "ci.yml") {
  // scripts/staging-fix.sh: main's push CI run on a commit, passed or not, created since a time (#6011, #8779).
  if (process.env.GH_REPO !== "acme/game" || flag["--branch"] !== "main" || flag["--event"] !== "push" || flag["--status"] !== undefined || !/^>=/.test(flag["--created"])) { process.stderr.write("unexpected ci run list\n"); process.exit(2); }
  if (st.ciFails) { process.stderr.write("HTTP 502\n"); process.exit(1); }
  const at = (st.pushed || {})[flag["--commit"]];
  out(at !== undefined && at >= flag["--created"].slice(2) ? [{ headSha: flag["--commit"] }] : []);
} else if (pos[0] === "pr" && pos[1] === "list") {
  out((st.prs || []).filter((p) => p.headRefName === flag["--head"] && flag["--state"] === "open"));
} else if (pos[0] === "pr" && pos[1] === "comment") {
  st.prs.find((p) => p.number === Number(pos[2])).comments.push(flag["--body"]);
  save();
} else if (pos[0] === "run" && pos[1] === "list") {
  if (flag["--workflow"] !== "super.yml" || flag["--branch"] !== "_staging" || flag["--status"] !== "success") { process.stderr.write("unexpected run list\n"); process.exit(2); }
  out(st.runs || []);
} else if (pos[0] === "issue" && pos[1] === "list") {
  // GitHub's search matches words, so a longer title holding them is listed too; the step keeps
  // the exact one.
  const words = /in:title "([^"]+)"/.exec(flag["--search"])[1];
  out(st.issues.filter((i) => (flag["--state"] === "all" || i.state === flag["--state"]) && i.title.includes(words)));
} else if (pos[0] === "issue" && pos[1] === "view") {
  out(issue(pos[2]));
} else if (pos[0] === "issue" && pos[1] === "create") {
  const number = st.issues.reduce((n, i) => Math.max(n, i.number), 0) + 1;
  // The first comment stands for the body as it was opened; body is the body now, which an edit rewrites.
  st.issues.push({ number, title: flag["--title"], state: "open", assignees: [], labels: [], comments: [given()], body: given() });
  save();
  process.stdout.write("https://github.com/acme/game/issues/" + number + "\n");
} else if (pos[0] === "issue" && pos[1] === "edit") {
  const i = issue(pos[2]);
  if (flag["--title"] !== undefined) {
    if (st.refuseRetitle) { process.stderr.write("refused\n"); process.exit(1); }
    i.title = flag["--title"];
  }
  if (flag["--add-assignee"] !== undefined) {
    if (st.refuseHandOver) { process.stderr.write("refused\n"); process.exit(1); }
    i.assignees.push({ login: flag["--add-assignee"] });
  }
  if (given() !== undefined) i.body = given();
  i.labels.push(...labels);
  save();
} else if (pos[0] === "issue" && pos[1] === "comment") {
  issue(pos[2]).comments.push(flag["--body"]);
  save();
} else if (pos[0] === "issue" && pos[1] === "close") {
  const i = issue(pos[2]);
  i.state = "closed";
  i.comments.push(flag["--comment"]);
  save();
} else {
  process.stderr.write("fake gh: unexpected " + argv.join(" ") + "\n");
  process.exit(2);
}
`;

  type ReportIssue = { number: number; title: string; state: string; closedAt?: string; assignees: { login: string }[]; labels: string[]; comments: string[]; body?: string };
  type ReportState = {
    issues: ReportIssue[];
    jobs: unknown[];
    refuseRetitle?: boolean;
    refuseHandOver?: boolean;
    /** The passing super runs on staging, newest first, and main's commits from `base` to the run's. */
    runs?: { headSha: string; displayTitle: string }[];
    compare?: { base: string; commits: { sha: string; commit: { message: string } }[] };
    /** When main's push CI run on each commit was created (#6011), and whether that lookup fails. */
    pushed?: Record<string, string>;
    ciFails?: boolean;
    /** The open pull requests, by head branch. */
    prs?: { number: number; headRefName: string; comments: string[] }[];
    /** Each job's log by its id, and the logs the step read (#6010). */
    logs?: Record<string, string>;
    logsRead?: string[];
    /** Each job's failures.json, as its `failures-*` artifact downloads (#6010). */
    failures?: { job: string; count: number; text: string }[];
  };

  // The step's script and its fixed settings, as super.yml has them.
  const reportBlock = SUPER.slice(SUPER.indexOf("\n  report:\n"));
  const step = reportBlock.slice(reportBlock.indexOf("        run: |\n") + "        run: |\n".length).split("\n");
  // The script ends where the indent does: the step after it uploads the run's line (#6077).
  const stepEnd = step.findIndex((line) => line !== "" && !line.startsWith("          "));
  const STEP = step.slice(0, stepEnd < 0 ? step.length : stepEnd).map((line) => line.slice(10)).join("\n");
  const setting = (name: string): string => new RegExp(`^ {10}${name}: "?([^"\\n]+)"?$`, "mu").exec(reportBlock)?.[1] ?? "";
  const DAILY = setting("DAILY_TITLE");
  const CANDIDATE = setting("CANDIDATE_TITLE");
  const BOT = setting("BOT_LOGIN");
  const FINDINGS = setting("FINDINGS_TITLE");
  const REPORT_ONLY = setting("REPORT_ONLY_JOBS");
  const SUSPECTS = setting("SUSPECTS_LISTED");
  const REPORT_ONLY_RUN = setting("REPORT_ONLY_RUN");
  const NEW_LISTED = setting("NEW_LISTED");
  const TESTED_CHARS = setting("TESTED_CHARS");
  const LOGS_READ = setting("LOGS_READ");

  const dirs: string[] = [];
  afterEach(() => {
    for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
  });

  const open = (number: number, title: string, assignees: string[] = []): ReportIssue =>
    ({ number, title, state: "open", assignees: assignees.map((login) => ({ login })), labels: [], comments: [] });

  /** Runs the step on staging (`staging`), on promotion pull request #9 (`promotion`) or on a dispatch of any other branch. */
  function report(on: string, red: boolean, state: ReportState, halves = "both", results = red ? "success failure success" : "success success", today = "2026-12-01", keys: Record<string, string[]> = {}): { status: number | null; output: string; state: ReportState; summary: string; line: string } {
    const dir = mkdtempSync(join(tmpdir(), "super-report-"));
    dirs.push(dir);
    mkdirSync(join(dir, "bin"));
    writeFileSync(join(dir, "bin/gh"), REPORT_GH);
    chmodSync(join(dir, "bin/gh"), 0o755);
    writeFileSync(join(dir, "state.json"), JSON.stringify(state));
    writeFileSync(join(dir, "step.sh"), STEP);
    writeFileSync(join(dir, "summary.txt"), "");
    // Each job's findings.json, as its `failures-*` artifact downloads (#6077).
    Object.entries(keys).forEach(([job, found], k) => {
      mkdirSync(join(dir, "failures", `failures-${k}`), { recursive: true });
      writeFileSync(join(dir, "failures", `failures-${k}`, "findings.json"), JSON.stringify({ job, keys: found, more: 0 }));
    });
    (state.failures ?? []).forEach((doc, k) => {
      mkdirSync(join(dir, "failures", `failures-tests-${k}`), { recursive: true });
      writeFileSync(join(dir, "failures", `failures-tests-${k}`, "failures.json"), JSON.stringify(doc));
    });
    const promotion = on === "promotion";
    const r = spawnSync("bash", [join(dir, "step.sh")], {
      encoding: "utf8",
      // The job's checkout: the step sources scripts/staging-fix.sh from it.
      cwd: ROOT,
      env: {
        PATH: `${join(dir, "bin")}:${process.env.PATH ?? ""}`,
        FAKE_GH_DIR: dir,
        GITHUB_STEP_SUMMARY: join(dir, "summary.txt"),
        FAILURES: join(dir, "failures"),
        FINDINGS_RESULT: join(dir, "findings-result.json"),
        RUN_LINE: join(dir, "run-line.json"),
        NEW_LISTED,
        TESTED_CHARS,
        LOGS_READ,
        TODAY: today,
        GH_REPO: "acme/game",
        REPO: "acme/game",
        RUN_ID: "88",
        RUN_ATTEMPT: "1",
        RUN_URL: "https://github.com/acme/game/actions/runs/88",
        REF: promotion ? "promote/20261123-4443938" : on === "staging" ? "_staging" : on,
        DEFAULT_BRANCH: "main",
        SHA: "44439387f0000000000000000000000000000000",
        EVENT: promotion ? "pull_request" : "workflow_dispatch",
        BASE: promotion ? "_production" : "",
        PR: promotion ? "9" : "",
        RESULTS: results,
        HALVES: halves,
        SUSPECTS_LISTED: SUSPECTS,
        REPORT_ONLY_RUN,
        DAILY_TITLE: DAILY,
        CANDIDATE_TITLE: CANDIDATE,
        BOT_LOGIN: BOT,
        REPORT_ONLY_JOBS: REPORT_ONLY,
        FINDINGS_TITLE: FINDINGS,
        STAGING_BRANCH: "_staging",
      },
    });
    const after = JSON.parse(readFileSync(join(dir, "state.json"), "utf8")) as ReportState;
    const line = existsSync(join(dir, "run-line.json")) ? readFileSync(join(dir, "run-line.json"), "utf8") : "";
    return { status: r.status, output: r.stdout + r.stderr, state: after, summary: readFileSync(join(dir, "summary.txt"), "utf8"), line };
  }

  const FUZZ = [{ name: "fuzz (1/4)", status: "completed", conclusion: "failure", html_url: "https://github.com/acme/game/actions/runs/88/job/1" }];
  const E2E = [{ name: "e2e (3/8)", status: "completed", conclusion: "failure", html_url: "https://github.com/acme/game/actions/runs/88/job/2" }];
  const handed = (i: ReportIssue): boolean =>
    i.assignees.some((a) => a.login === BOT) && ["bot:build", "priority:high", "difficulty:hard"].every((l) => i.labels.includes(l));

  it("reads its titles and who fixes them from the step's settings", () => {
    expect(DAILY).toBe("CI: daily super run failed");
    expect(CANDIDATE).toBe("CI: super run failed on a production candidate");
    expect(BOT).toBe("jgoetzmann-bot");
    expect(FINDINGS).toBe("CI: super run's report-only jobs failed");
    expect(STEP).toContain("set -euo pipefail");
  });

  // #5287: the jobs that leave the run green on failure are exactly REPORT_ONLY_JOBS.
  it("names in REPORT_ONLY_JOBS exactly the jobs that carry continue-on-error", () => {
    const jobs = SUPER.slice(SUPER.indexOf("\njobs:\n"));
    const blocks = jobs.split(/^ {2}(?=[a-z0-9-]+:$)/mu).slice(1);
    const named = (block: string): string => (/^ {4}name: ([^\n]+)$/mu.exec(block)?.[1] ?? "").replace(/ \(.*$/u, "");
    const lenient = blocks.filter((b) => /^ {4}continue-on-error: true\b/mu.test(b)).map(named);
    expect([...new Set(lenient)].sort()).toEqual(REPORT_ONLY.split(",").sort());
    expect(lenient).toEqual(expect.arrayContaining(["fuzz", "ai gates", "daily tests", "coverage", "notebooks"]));
    for (const gating of ["release build", "wasm and client build", "e2e", "e2e component", "web", "db", "report"]) {
      expect(lenient, gating).not.toContain(gating);
    }
  });

  it("reports a report-only failure on its own issue for the bot, and closes staging's: production waits on nothing", () => {
    const r = report("staging", false, { issues: [open(4, DAILY, [BOT])], jobs: FUZZ });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => [i.number, i.title, i.state])).toEqual([[4, DAILY, "closed"], [5, FINDINGS, "open"]]);
    const findings = r.state.issues[1] as ReportIssue;
    expect(handed(findings)).toBe(true);
    expect(findings.comments[0]).toContain("[fuzz (1/4)](https://github.com/acme/game/actions/runs/88/job/1)");
    expect(findings.comments[0]).toContain("These jobs hold neither `_staging` nor production");
    expect(r.state.issues[0]?.comments.at(-1)).toContain("passed every gating job.");
  });

  it("calls a run red only for a gating job, whatever `needs` reads for a report-only one", () => {
    // Were `needs` to read a report-only job's failure as `failure`, RESULTS would hold it: still not red.
    const r = report("staging", true, { issues: [], jobs: FUZZ });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => i.title)).toEqual([FINDINGS]);
  });

  it("comments on the open findings issue when report-only jobs fail again, and keeps who has it", () => {
    const r = report("promotion", false, { issues: [open(7, FINDINGS, ["someone"])], jobs: FUZZ });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues).toHaveLength(1);
    expect(r.state.issues[0]?.comments).toHaveLength(1);
    expect(r.state.issues[0]?.comments[0]).toContain("on #9, the promotion of `44439387f000` into production, found 1 finding(s) in its report-only jobs that nobody was handed yet");
    expect(r.state.issues[0]?.labels).toEqual([]);
  });

  it("reports a gating failure and a report-only one each on its own issue, listing each job once", () => {
    const r = report("staging", true, { issues: [], jobs: [...E2E, ...FUZZ] });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => i.title).sort()).toEqual([DAILY, FINDINGS].sort());
    const daily = r.state.issues.find((i) => i.title === DAILY) as ReportIssue;
    const findings = r.state.issues.find((i) => i.title === FINDINGS) as ReportIssue;
    expect(daily.comments[0]).toContain("[e2e (3/8)]");
    expect(daily.comments[0]).not.toContain("fuzz (1/4)");
    expect(findings.comments[0]).toContain("[fuzz (1/4)]");
    expect(findings.comments[0]).not.toContain("e2e (3/8)");
    expect(handed(daily) && handed(findings)).toBe(true);
  });

  it("closes the findings issue on a run whose report-only jobs all pass, and never on a red one", () => {
    const red = report("staging", true, { issues: [open(7, FINDINGS, [BOT])], jobs: [{ ...E2E[0], name: "release build" }] });
    expect(red.status, red.output).toBe(0);
    expect(red.state.issues.find((i) => i.number === 7)?.state).toBe("open");
    const green = report("staging", false, { issues: [open(7, FINDINGS, [BOT])], jobs: [] });
    expect(green.status, green.output).toBe(0);
    expect(green.state.issues.map((i) => [i.number, i.state])).toEqual([[7, "closed"]]);
    expect(green.state.issues[0]?.comments.at(-1)).toContain("passed every report-only job, and no finding stands");
  });

  it("calls a red result the API lists no job for red, with the run's link standing in", () => {
    const r = report("staging", true, { issues: [], jobs: [] });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => i.title)).toEqual([DAILY]);
    expect(r.state.issues[0]?.comments[0]).toContain("| [the run](https://github.com/acme/game/actions/runs/88) | a job did not pass; see the run |");
  });

  it("reports a red promotion on staging's open issue, opening no issue of its own", () => {
    const r = report("promotion", true, { issues: [open(4, DAILY, [BOT])], jobs: E2E });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => i.title)).toEqual([DAILY]);
    const daily = r.state.issues[0] as ReportIssue;
    expect(daily.comments).toHaveLength(1);
    expect(daily.comments[0]).toContain("on #9, the promotion of `44439387f000` into production, failed:");
    expect(daily.comments[0]).toContain("[e2e (3/8)](https://github.com/acme/game/actions/runs/88/job/2)");
    expect(daily.comments[0]).toContain("one red `_staging`, one issue, one fix");
    // Already the bot's: nothing is added.
    expect(daily.labels).toEqual([]);
  });

  it("hands staging's open issue to the bot when a red promotion reports on it and nobody has it", () => {
    const r = report("promotion", true, { issues: [open(4, DAILY)], jobs: E2E });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues).toHaveLength(1);
    expect(handed(r.state.issues[0] as ReportIssue)).toBe(true);
  });

  it("opens a red promotion's own issue for the bot when staging has none open", () => {
    const r = report("promotion", true, { issues: [], jobs: E2E });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => i.title)).toEqual([CANDIDATE]);
    expect(handed(r.state.issues[0] as ReportIssue)).toBe(true);
  });

  it("takes a promotion's open issue over for a red run on staging, retitled so the freeze finds it", () => {
    const r = report("staging", true, { issues: [open(5, CANDIDATE, [BOT])], jobs: E2E });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => [i.number, i.title])).toEqual([[5, DAILY]]);
    const taken = r.state.issues[0] as ReportIssue;
    expect(taken.comments).toHaveLength(1);
    expect(taken.comments[0]).toContain("on `_staging` (`4443938`, workflow_dispatch) failed:");
    expect(taken.comments[0]).toContain(`This issue was a promotion's red run ("${CANDIDATE}")`);
    expect(taken.comments[0]).toContain("`_staging` holds still until this issue closes");
  });

  it("opens staging's issue as before when the promotion's will not take a new title", () => {
    const r = report("staging", true, { issues: [open(5, CANDIDATE, [BOT])], jobs: E2E, refuseRetitle: true });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => [i.number, i.title])).toEqual([[5, CANDIDATE], [6, DAILY]]);
    expect(handed(r.state.issues[1] as ReportIssue)).toBe(true);
    expect(r.state.issues[1]?.comments[0]).not.toContain("This issue was a promotion's red run");
  });

  it("opens staging's issue for the bot when neither is open, and comments on it when it is", () => {
    const first = report("staging", true, { issues: [], jobs: E2E });
    expect(first.status, first.output).toBe(0);
    expect(first.state.issues.map((i) => i.title)).toEqual([DAILY]);
    expect(handed(first.state.issues[0] as ReportIssue)).toBe(true);
    const again = report("staging", true, first.state);
    expect(again.state.issues).toHaveLength(1);
    expect(again.state.issues[0]?.comments).toHaveLength(2);
  });

  // #6016: the halves run apart, and each reports only its own.
  it("#6016 a gating run closes staging's issue but never the findings issue, whose jobs it did not run", () => {
    const r = report("staging", false, { issues: [open(4, DAILY, [BOT]), open(5, FINDINGS, [BOT])], jobs: [] }, "gating");
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => [i.number, i.state])).toEqual([[4, "closed"], [5, "open"]]);
    // A gating run's skipped report-only jobs are not red.
    const skipped = report("staging", false, { issues: [], jobs: [] }, "gating");
    expect(skipped.state.issues).toEqual([]);
  });

  it("#6016 a report-only run reports on the findings issue alone, its build's failure included, and leaves staging's issue be", () => {
    const green = report("staging", false, { issues: [open(4, DAILY, [BOT]), open(5, FINDINGS, [BOT])], jobs: [] }, "report-only");
    expect(green.status, green.output).toBe(0);
    expect(green.state.issues.map((i) => [i.number, i.state])).toEqual([[4, "open"], [5, "closed"]]);
    const build = [{ ...E2E[0], name: "release build" }];
    const red = report("staging", true, { issues: [], jobs: build }, "report-only");
    expect(red.status, red.output).toBe(0);
    expect(red.state.issues.map((i) => i.title)).toEqual([FINDINGS]);
    expect(red.state.issues[0]?.comments[0]).toContain("[release build](https://github.com/acme/game/actions/runs/88/job/2)");
    const unlisted = report("staging", true, { issues: [], jobs: [] }, "report-only");
    expect(unlisted.state.issues.map((i) => i.title)).toEqual([FINDINGS]);
    expect(unlisted.state.issues[0]?.comments[0]).toContain("| [the run](https://github.com/acme/game/actions/runs/88) | a job did not pass; see the run |");
  });

  it("#6016 lists a red staging run's suspects: main's commits since the last commit a gating run passed on", () => {
    expect(SUSPECTS).toBe("50");
    expect(REPORT_ONLY_RUN).toBe("super (report-only)");
    const base = "aaaaaaaaaaaa0000000000000000000000000000";
    const commits = ["b1", "b2", "b3"].map((n, i) => ({ sha: `${n}${String(i).repeat(38)}`, commit: { message: `Patch: change ${n} (#${i + 10})\n\nbody` } }));
    const state = (): ReportState => ({
      issues: [],
      jobs: E2E,
      // The report-only run is newer, but tested no gating job.
      runs: [{ headSha: "ffffffffffff0000000000000000000000000000", displayTitle: REPORT_ONLY_RUN }, { headSha: base, displayTitle: "super (gating)" }],
      compare: { base, commits },
    });
    const r = report("staging", true, state(), "gating");
    expect(r.status, r.output).toBe(0);
    const body = r.state.issues[0]?.comments[0] ?? "";
    expect(body).toContain("The suspects: the 3 commit(s) since `aaaaaaaaaaaa`, the last commit of `_staging` a run passed every gating job on (`git log aaaaaaaaaaaa..44439387f000`):\n- `b322222` Patch: change b3 (#12)\n- `b211111` Patch: change b2 (#11)\n- `b100000` Patch: change b1 (#10)\n");
    // Past SUSPECTS_LISTED, the oldest are counted, not listed.
    const many = state();
    many.compare = { base, commits: Array.from({ length: 52 }, (_, i) => ({ sha: `c${String(i).padStart(6, "0")}${"0".repeat(33)}`, commit: { message: `change ${i}` } })) };
    const long = report("staging", true, many, "gating").state.issues[0]?.comments[0] ?? "";
    expect(long).toContain("- `c000051` change 51\n");
    expect(long).toContain("- `c000002` change 2\n- … and 2 older\n");
    expect(long).not.toContain("change 1\n");
    // None when the lookup fails, and none on a promotion's run.
    const lost = report("staging", true, { ...state(), compare: undefined }, "gating");
    expect(lost.status, lost.output).toBe(0);
    expect(lost.state.issues[0]?.comments[0]).not.toContain("The suspects");
    expect(report("promotion", true, state(), "gating").state.issues[0]?.comments[0]).not.toContain("The suspects");
  });

  it("closes a promotion's issue when its run passes, never staging's", () => {
    const r = report("promotion", false, { issues: [open(4, DAILY, [BOT]), open(5, CANDIDATE, [BOT])], jobs: [] });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues.map((i) => [i.number, i.state])).toEqual([[4, "open"], [5, "closed"]]);
  });

  // #6010: a job at its time limit ends cancelled, and so does the step it was in.
  it("#6010 names the step a job ran out of time in", () => {
    const jobs = [{
      ...E2E[0],
      conclusion: "cancelled",
      steps: [{ name: "Set up job", conclusion: "success" }, { name: "the e2e specs of this shard", conclusion: "cancelled" }, { name: "keep the evidence", conclusion: "skipped" }],
    }];
    const r = report("staging", true, { issues: [], jobs });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues[0]?.comments[0]).toContain('| [e2e (3/8)](https://github.com/acme/game/actions/runs/88/job/2) | cancelled: out of time in the step "the e2e specs of this shard" |');
  });

  // #6010, #6611: both db jobs failed pulling postgres:16, before any test, and left no failures.json,
  // so the issue had nothing under its table and the night bot stopped for a person to read two logs.
  it("#6010 gives a red job that left no failures.json its failed step's last lines, and a job that did its tests", () => {
    const DB = { name: "db (sql invariants)", status: "completed", conclusion: "failure", html_url: "https://github.com/acme/game/actions/runs/88/job/7",
      steps: [{ name: "Set up job", conclusion: "success" }, { name: "pre-pull postgres", conclusion: "failure" }, { name: "sql invariants", conclusion: "skipped" }] };
    const log = [
      "2026-12-11T20:06:50.1000000Z ##[group]Run sh scripts/pull-image.sh postgres:16",
      "2026-12-11T20:06:54.1000000Z Error response from daemon: failed to fetch oauth token: 500 Internal Server Error",
      "2026-12-11T20:06:54.2000000Z ##[error]Process completed with exit code 1.",
      "2026-12-11T20:06:54.3000000Z Post job cleanup.",
    ].join("\n");
    const spec = "45-economy-loop.cy.ts: the economy loop > a new account\n  AssertionError: never found it\n  replay: pnpm --dir e2e exec cypress run --spec 'cypress/**/45-economy-loop.cy.ts'";
    const r = report("staging", true, { issues: [], jobs: [...E2E, DB], logs: { "7": log, "2": "never read" }, failures: [{ job: "e2e (3/8)", count: 1, text: spec }] });
    expect(r.status, r.output).toBe(0);
    const body = r.state.issues[0]?.comments[0] ?? "";
    expect(body).toContain("**e2e (3/8)** (1 failing):\n\n```text\n45-economy-loop.cy.ts: the economy loop > a new account");
    expect(body).toContain('**db (sql invariants)** (no failing test found):\n\n```text\nno failing test was found in this job\'s output; the step "pre-pull postgres" ended with these lines of its log:');
    expect(body).toContain("  Error response from daemon: failed to fetch oauth token: 500 Internal Server Error\n  error: Process completed with exit code 1.\n```");
    expect(body).not.toContain("Post job cleanup");
    // Only the job with no block had its log read.
    expect(r.state.logsRead).toEqual(["repos/acme/game/actions/jobs/7/logs"]);
  });

  it("#6010 leaves a row as it is when its job's log cannot be read", () => {
    const r = report("staging", true, { issues: [], jobs: E2E });
    expect(r.status, r.output).toBe(0);
    expect(r.state.issues[0]?.comments[0]).not.toContain("```text");
    expect(r.output).toContain("::warning::could not read the log of e2e (3/8)");
    // The warning goes to the run's log, never into the issue (the blocks are read through `$(...)`).
    expect(r.state.issues[0]?.comments[0]).not.toContain("::warning::");
  });

  // #6077: six "report-only jobs failed" issues in a row carried one standing fuzz seed, each a new
  // planning run. The step keeps scripts/findings.py's table in the issue and hands over what is new.
  describe("#6077 a report-only finding has an identity and an age", () => {
    const SEED = "fuzz plain seed 1207 (I7)";
    const OTHER = "fuzz plain seed 3311 (I7)";
    const day = (n: number): string => `2026-12-0${n}`;
    const findings = (s: ReportState): ReportIssue[] => s.issues.filter((i) => i.title === FINDINGS);
    const run = (state: ReportState, n: number, keys: string[] | null, halves = "report-only"): ReturnType<typeof report> =>
      report("staging", false, { ...state, jobs: keys === null ? [{ ...FUZZ[0], conclusion: "success" }] : FUZZ }, halves, "success success", day(n), keys === null ? {} : { "fuzz (1/4)": keys });

    it("opens the issue with the table, names what is new in a comment and hands it to the bot", () => {
      const r = run({ issues: [], jobs: [] }, 1, [SEED]);
      expect(r.status, r.output).toBe(0);
      const issue = findings(r.state)[0] as ReportIssue;
      expect(issue.body).toContain(`| \`${SEED}\` | fuzz (1/4) | 2026-12-01, [run 88](https://github.com/acme/game/actions/runs/88) | 2026-12-01, [run 88](https://github.com/acme/game/actions/runs/88) | 1 | new |`);
      expect(issue.body).toContain("**1 standing finding(s)**, the oldest first seen 2026-12-01");
      expect(issue.comments).toHaveLength(2);
      expect(issue.comments[1]).toContain("found 1 finding(s) in its report-only jobs that nobody was handed yet (1 stand in all");
      expect(issue.comments[1]).toContain(`- \`${SEED}\``);
      expect(handed(issue)).toBe(true);
      expect(JSON.parse(r.line)).toEqual({ date: "2026-12-01", run: 88, commit: "44439387f0000000000000000000000000000000", halves: "report-only", gating: "not run", findings: 1, oldest_days: 0 });
    });

    it("updates the table in place when the same seed fails again, with no new comment and no second hand-over", () => {
      const first = run({ issues: [], jobs: [] }, 1, [SEED]);
      const second = run(first.state, 2, [SEED]);
      expect(second.status, second.output).toBe(0);
      const issue = findings(second.state)[0] as ReportIssue;
      expect(findings(second.state)).toHaveLength(1);
      expect(issue.comments).toHaveLength(2);
      expect(issue.body).toMatch(/\| 2026-12-01, \[run 88\]\([^)]+\) \| 2026-12-02, \[run 88\]\([^)]+\) \| 2 \| {2}\|/u);
      expect(issue.labels).toEqual(["bot:build", "priority:high", "difficulty:hard"]);
      expect(second.output).toContain("was handed over before: no comment, and nothing is handed over again");
      expect(JSON.parse(second.line)).toMatchObject({ findings: 1, oldest_days: 1 });
    });

    it("a successor of a closed issue keeps the first-seen date and is no new planning run, unless a finding is new", () => {
      const first = run({ issues: [], jobs: [] }, 1, [SEED]);
      // A pull request closed the issue, and the seed still fails.
      (first.state.issues[0] as ReportIssue).state = "closed";
      const second = run(first.state, 2, [SEED]);
      expect(second.status, second.output).toBe(0);
      expect(findings(second.state).map((i) => i.state)).toEqual(["closed", "open"]);
      const successor = findings(second.state)[1] as ReportIssue;
      expect(successor.body).toMatch(/\| 2026-12-01, \[run 88\]\([^)]+\) \| 2026-12-02, /u);
      expect(successor.comments).toHaveLength(1);
      expect(successor.assignees).toEqual([]);
      expect(successor.labels).toEqual([]);
      // A new seed beside it is handed over, and it alone is named.
      const third = run(second.state, 3, [SEED, OTHER]);
      const now = findings(third.state)[1] as ReportIssue;
      expect(now.comments).toHaveLength(2);
      expect(now.comments[1]).toContain(`- \`${OTHER}\``);
      expect(now.comments[1]).not.toContain(`- \`${SEED}\``);
      expect(handed(now)).toBe(true);
    });

    it("stays open until three runs running did not see the finding, then closes", () => {
      let r = run({ issues: [], jobs: [] }, 1, [SEED]);
      for (const n of [2, 3]) {
        r = run(r.state, n, null);
        expect(r.status, r.output).toBe(0);
        expect(findings(r.state)[0]?.state).toBe("open");
        expect(findings(r.state)[0]?.body).toContain(`| not seen in ${n - 1} run(s) |`);
      }
      // A gating run never ran the job, so it counts for nothing.
      r = run(r.state, 4, null, "gating");
      expect(findings(r.state)[0]?.state).toBe("open");
      r = run(r.state, 5, null);
      expect(findings(r.state)[0]?.state).toBe("closed");
      expect(findings(r.state)[0]?.comments.at(-1)).toContain("no finding stands: none was seen in 3 runs running.");
    });

    it("leaves a finding unhanded when the hand-over fails, so the next run tries again", () => {
      const first = run({ issues: [], jobs: [], refuseHandOver: true }, 1, [SEED]);
      expect(first.status, first.output).toBe(0);
      expect(first.output).toContain("could not hand");
      const second = run({ ...first.state, refuseHandOver: false }, 2, [SEED]);
      const issue = findings(second.state)[0] as ReportIssue;
      expect(issue.comments).toHaveLength(3);
      expect(handed(issue)).toBe(true);
    });
  });

  // #6011: five of thirty "daily super run failed" issues reported something already known. The six
  // cases of the report's decision: the four the issue changes or keeps, a first red run, and the fold.
  describe("#6011 the super run reports a failure once", () => {
    const SHA = "44439387f0000000000000000000000000000000";
    const closed = (number: number, closedAt: string): ReportIssue => ({ ...open(number, DAILY, [BOT]), state: "closed", closedAt });

    it("case 1, a first red run on staging: opens the one issue and hands it to the bot", () => {
      const r = report("staging", true, { issues: [], jobs: E2E });
      expect(r.status, r.output).toBe(0);
      expect(r.state.issues.map((i) => [i.title, i.state])).toEqual([[DAILY, "open"]]);
      expect(handed(r.state.issues[0] as ReportIssue)).toBe(true);
    });

    it("case 2, one open issue at a time: a later red run on staging comments on it and opens nothing", () => {
      // The open issue is the run's, however old the last fix: no lookup is made.
      const r = report("staging", true, { issues: [closed(3, "2026-11-20T10:00:00Z"), open(4, DAILY, [BOT])], jobs: E2E, ciFails: true });
      expect(r.status, r.output).toBe(0);
      expect(r.state.issues.map((i) => [i.number, i.state, i.comments.length])).toEqual([[3, "closed", 0], [4, "open", 1]]);
    });

    it("case 3, a commit that lacks the last fix: comments on the closed issue, opens nothing and hands nothing over", () => {
      // #4284: the run tested a commit pushed an hour before #3's fix closed it.
      const state: ReportState = { issues: [closed(2, "2026-11-19T08:00:00Z"), closed(3, "2026-11-20T10:00:00Z"), open(7, CANDIDATE, [BOT])], jobs: E2E, pushed: { [SHA]: "2026-11-20T09:00:00Z" } };
      const r = report("staging", true, state);
      expect(r.status, r.output).toBe(0);
      expect(r.state.issues.map((i) => [i.number, i.title, i.state])).toEqual([[2, DAILY, "closed"], [3, DAILY, "closed"], [7, CANDIDATE, "open"]]);
      const said = r.state.issues[1]?.comments ?? [];
      expect(said).toHaveLength(1);
      expect(said[0]).toContain("failed, but it tested `44439387f000`, pushed before this closed (2026-11-20T10:00:00Z), so it never tested this issue's fix.");
      expect(said[0]).toContain("`_staging` moves to a commit that has the fix");
      expect(said[0]).toContain("[e2e (3/8)](https://github.com/acme/game/actions/runs/88/job/2)");
      expect(r.state.issues[1]?.labels).toEqual([]);
      expect(r.state.issues[2]?.comments).toEqual([]);
      expect(r.output).toContain("commented on #3, closed at 2026-11-20T10:00:00Z");
    });

    it("case 3, a commit pushed after the last fix closed is a new failure, and so is one whose push cannot be read", () => {
      const after = report("staging", true, { issues: [closed(3, "2026-11-20T10:00:00Z")], jobs: E2E, pushed: { [SHA]: "2026-11-20T10:00:00Z" } });
      expect(after.status, after.output).toBe(0);
      expect(after.state.issues.map((i) => [i.number, i.state])).toEqual([[3, "closed"], [4, "open"]]);
      expect(after.state.issues[0]?.comments).toEqual([]);
      expect(handed(after.state.issues[1] as ReportIssue)).toBe(true);
      const unread = report("staging", true, { issues: [closed(3, "2026-11-20T10:00:00Z")], jobs: E2E, ciFails: true });
      expect(unread.status, unread.output).toBe(0);
      expect(unread.state.issues.map((i) => [i.number, i.state])).toEqual([[3, "closed"], [4, "open"]]);
    });

    it("case 4, a side branch: never the daily title, on its pull request or in the run's summary", () => {
      // #5927: a branch's run opened the daily issue, and staging's next red run adopted it.
      const none = report("claude/audit-daily-tests", true, { issues: [], jobs: [...E2E, ...FUZZ] });
      expect(none.status, none.output).toBe(0);
      expect(none.state.issues).toEqual([]);
      expect(none.summary).toContain("on `claude/audit-daily-tests` (`4443938`, workflow_dispatch) failed:");
      expect(none.summary).toContain("[e2e (3/8)]");
      expect(none.summary).toContain("[fuzz (1/4)]");
      expect(none.summary).toContain("It opens no issue and is not handed to the night bot.");
      expect(none.output).toContain("has no open pull request to comment on");

      const prs = [{ number: 12, headRefName: "claude/audit-daily-tests", comments: [] }, { number: 13, headRefName: "other", comments: [] }];
      const withPr = report("claude/audit-daily-tests", true, { issues: [open(4, DAILY, [BOT]), open(5, FINDINGS, [BOT])], jobs: E2E, prs });
      expect(withPr.status, withPr.output).toBe(0);
      expect(withPr.state.prs?.map((pr) => pr.comments.length)).toEqual([1, 0]);
      expect(withPr.state.prs?.[0]?.comments[0]).toContain("so the branch's author fixes it");
      // Staging's issues are neither commented on nor closed by a branch's run, red or green.
      expect(withPr.state.issues.map((i) => [i.state, i.comments.length])).toEqual([["open", 0], ["open", 0]]);
      const green = report("claude/audit-daily-tests", false, withPr.state);
      expect(green.state.issues.map((i) => [i.state, i.comments.length])).toEqual([["open", 0], ["open", 0]]);
      // The default branch is a branch like any other: its commits are staging's to test.
      const main = report("main", true, { issues: [open(4, DAILY, [BOT])], jobs: E2E });
      expect(main.state.issues.map((i) => [i.state, i.comments.length])).toEqual([["open", 0]]);
      expect(report("main", false, main.state).state.issues[0]?.state).toBe("open");
    });

    it("case 5, a run none of whose jobs ran: opens nothing and closes nothing", () => {
      const state: ReportState = { issues: [open(4, DAILY, [BOT]), open(5, FINDINGS, [BOT])], jobs: [] };
      for (const on of ["staging", "promotion", "a-branch"]) {
        const r = report(on, false, state, "both", "skipped skipped skipped");
        expect(r.status, r.output).toBe(0);
        expect(r.state.issues.map((i) => [i.state, i.comments.length]), on).toEqual([["open", 0], ["open", 0]]);
        expect(r.summary).toContain("no job of this run ran, so nothing is reported");
      }
      // One job that ran is a run: the same results with a success close staging's issue.
      const ran = report("staging", false, state, "gating", "success skipped skipped");
      expect(ran.state.issues.map((i) => i.state)).toEqual(["closed", "open"]);
    });

    it("case 6, a promotion's red run on the commit staging's issue reports: one issue, not two (#4599, #4604)", () => {
      const r = report("promotion", true, { issues: [open(4, DAILY, [BOT])], jobs: E2E });
      expect(r.status, r.output).toBe(0);
      expect(r.state.issues.map((i) => [i.number, i.title])).toEqual([[4, DAILY]]);
      expect(r.state.issues[0]?.comments[0]).toContain("one red `_staging`, one issue, one fix");
    });
  });
});
