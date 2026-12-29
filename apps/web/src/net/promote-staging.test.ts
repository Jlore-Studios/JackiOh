// scripts/promote-staging.sh (#3275): `_staging` fast-forwards to main's newest green commit, never
// backwards, except while super on staging is red (the freeze). Each case runs the real script in a
// throwaway clone with a JSON-backed `gh` stand-in.

import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it, vi } from "vitest";

vi.setConfig({ testTimeout: 60_000 });

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const SCRIPT = join(ROOT, "scripts/promote-staging.sh");
const WORKFLOW = readFileSync(join(ROOT, ".github/workflows/promote-staging.yml"), "utf8");
const DEPLOY = readFileSync(join(ROOT, ".github/workflows/deploy-staging.yml"), "utf8");
const SUPER = readFileSync(join(ROOT, ".github/workflows/super.yml"), "utf8");
const NOW = Date.parse("2026-11-06T12:00:00Z") / 1000;
/** The super run's gating half on staging, as `test_staging` starts it (#6016). */
const GATING = "super.yml --ref _staging -f halves=gating";

const FAKE_GH = String.raw`#!/usr/bin/env node
const fs = require("fs");
const path = require("path");
const cp = require("child_process");
const file = path.join(process.env.FAKE_GH_DIR, "state.json");
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
const VALUE = new Set(["--workflow", "--branch", "--event", "--status", "--limit", "--json", "--jq", "--commit", "--created", "--state", "--search", "--title", "--body", "--ref", "--add-assignee", "-f"]);
const pos = [];
const flag = {};
const labels = [];
for (let i = 0; i < argv.length; i++) {
  if (argv[i] === "--add-label") labels.push(argv[++i]);
  else if (VALUE.has(argv[i])) flag[argv[i]] = argv[++i];
  else pos.push(argv[i]);
}
st.log.push(argv.join(" "));
const save = () => fs.writeFileSync(file, JSON.stringify(st));
save();
// A transient read failure: every run list and issue list whose arguments hold one of
// these fails, as GitHub's API does when it hiccups. Writes and api reads are unaffected.
const failRead = (st.failReads || []).some((s) => argv.join(" ").includes(s));
function out(data) {
  const r = cp.spawnSync("jq", ["-r", flag["--jq"]], { input: JSON.stringify(data), encoding: "utf8" });
  if (r.status !== 0) { process.stderr.write(r.stderr); process.exit(1); }
  process.stdout.write(r.stdout);
}
if (pos[0] === "run" && pos[1] === "list" && flag["--workflow"] === "ci.yml") {
  if (failRead) { process.stderr.write("transient read failure\n"); process.exit(1); }
  // A push run is on main; a merge-queue build is on the queue's own branch, so it is listed by its
  // event alone (#6039).
  const queue = flag["--event"] === "merge_group";
  // Only a commit's own push run may be listed whatever became of it (#8779).
  const any = !queue && flag["--status"] === undefined && flag["--commit"] !== undefined;
  if ((queue ? flag["--branch"] !== undefined : flag["--branch"] !== "main" || flag["--event"] !== "push") || (!any && flag["--status"] !== "success")) { process.stderr.write("unexpected run list\n"); process.exit(2); }
  // Newest run first, as GitHub lists them; --created ">=<time>" keeps the runs created since then.
  const since = flag["--created"] === undefined ? "" : flag["--created"].replace(/^>=/, "");
  const runs = [...(queue ? st.queued || [] : any ? Object.keys(st.created) : st.green)].reverse()
    .filter((sha) => flag["--commit"] === undefined || sha === flag["--commit"])
    .filter((sha) => since === "" || st.created[sha] >= since);
  out(runs.map((headSha) => ({ headSha, ...(any ? (st.pushRuns || {})[headSha] || { status: "completed", conclusion: "success" } : {}) })));
} else if (pos[0] === "run" && pos[1] === "list" && flag["--workflow"] === "super.yml") {
  if (failRead) { process.stderr.write("transient read failure\n"); process.exit(1); }
  if (flag["--branch"] !== "_staging") { process.stderr.write("unexpected super run list\n"); process.exit(2); }
  out(st.super);
} else if (pos[0] === "issue" && pos[1] === "list" && flag["--search"] === 'in:title "CI: staging deploy rolled back"') {
  if (failRead) { process.stderr.write("transient read failure\n"); process.exit(1); }
  // The hold (#6018): the open issues, which the script reads by their exact title.
  if (flag["--state"] !== "open") { process.stderr.write("unexpected issue list\n"); process.exit(2); }
  out(st.issues.filter((i) => i.state === "OPEN"));
} else if (pos[0] === "issue" && pos[1] === "list") {
  if (failRead) { process.stderr.write("transient read failure\n"); process.exit(1); }
  if (flag["--state"] !== "all" || !flag["--search"].includes('in:title "CI: daily super run failed"')) { process.stderr.write("unexpected issue list\n"); process.exit(2); }
  out(st.issues);
} else if (pos[0] === "issue" && pos[1] === "create") {
  const number = 100 + st.issues.length;
  st.issues.push({ number, title: flag["--title"], state: "OPEN", closedAt: null, body: flag["--body"] });
  save();
  process.stdout.write("https://github.com/acme/game/issues/" + number + "\n");
} else if (pos[0] === "issue" && pos[1] === "edit") {
  st.edits.push({ number: Number(pos[2]), assignee: flag["--add-assignee"], labels });
  save();
} else if (pos[0] === "workflow" && pos[1] === "run") {
  if (st.startFails || (st.refusedTokens || []).includes(process.env.GH_TOKEN)) { process.stderr.write("HTTP 403\n"); process.exit(1); }
  // A workflow file from before #6016 declares no input, and GitHub refuses a dispatch that names one.
  if (st.noHalves && flag["-f"] !== undefined) { process.stderr.write("HTTP 422: Unexpected inputs provided: [\"halves\"]\n"); process.exit(1); }
  (st.startedAs ??= []).push(process.env.GH_TOKEN);
  st.started.push(pos[2] + " --ref " + flag["--ref"] + (flag["-f"] === undefined ? "" : " -f " + flag["-f"]));
  save();
} else if (pos[0] === "api" && /^repos\/acme\/game\/activity\?ref=refs\/heads\/_staging&per_page=1$/.test(pos[1])) {
  if (st.activityFails) { process.stderr.write("HTTP 403\n"); process.exit(1); }
  out(st.pushedAt ? [{ timestamp: st.pushedAt, activity_type: "push", ref: "refs/heads/_staging" }] : []);
} else { process.stderr.write("fake gh: unsupported " + argv.join(" ") + "\n"); process.exit(2); }
`;

interface SuperRun { status: string; conclusion: string | null; headSha: string; updatedAt: string; url: string; displayTitle?: string }
interface Issue { number: number; title: string; state: string; closedAt: string | null; body?: string }
interface Gh {
  /** The commits whose push-to-main CI run passed, oldest first. */
  green: string[];
  /** The commits whose merge-queue build passed, oldest first (#6039). */
  queued?: string[];
  /** When each commit's push-to-main CI run was created. */
  created: Record<string, string>;
  /** What became of a push run, where it did not pass (#8779). */
  pushRuns?: Record<string, { status: string; conclusion: string | null }>;
  pushedAt: string;
  activityFails: boolean;
  /** Substrings of a `run list` or `issue list` invocation that fail it (a transient read failure). */
  failReads: string[];
  /** The super runs on staging, newest first. */
  super: SuperRun[];
  issues: Issue[];
  edits: { number: number; assignee: string; labels: string[] }[];
  /** The workflow runs it started. */
  started: string[];
  startFails: boolean;
  /** The token each of them was started with. */
  startedAs?: string[];
  /** The tokens GitHub refuses to start a run with. */
  refusedTokens?: string[];
  /** Staging's super.yml predates the `halves` input (#6016), so a dispatch naming it is refused. */
  noHalves?: boolean;
  log: string[];
}
interface World { root: string; origin: string; work: string; bin: string; sha: Record<string, string> }
const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

const git = (cwd: string, ...args: string[]): string =>
  execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", ...args], { cwd, encoding: "utf8" }).trim();
const stateFile = (w: World): string => join(w.root, "gh", "state.json");
const gh = (w: World): Gh => JSON.parse(readFileSync(stateFile(w), "utf8")) as Gh;
const edit = (w: World, change: (state: Gh) => void): void => {
  const state = gh(w);
  change(state);
  writeFileSync(stateFile(w), JSON.stringify(state));
};
const staging = (w: World): string => git(w.origin, "rev-parse", "refs/heads/_staging");
const ago = (minutes: number): string => new Date((NOW - minutes * 60) * 1000).toISOString().replace(/\.\d+Z$/u, "Z");

/** When staging was last pushed, `minutes` before NOW. */
const pushedAgo = (w: World, minutes: number): void =>
  edit(w, (s) => {
    s.pushedAt = ago(minutes);
  });

/** A commit on main, pushed `minutes` before NOW, and recorded green unless `green` is false. */
function commit(w: World, name: string, green = true, minutes = 0): string {
  writeFileSync(join(w.work, "app.txt"), `${name}\n`);
  git(w.work, "add", "-A");
  git(w.work, "commit", "-q", "-m", `change ${name}`);
  git(w.work, "push", "-q", "origin", "main");
  const sha = git(w.work, "rev-parse", "HEAD");
  w.sha[name] = sha;
  edit(w, (s) => {
    s.created[sha] = ago(minutes);
    if (green) s.green.push(sha);
  });
  return sha;
}

/** A commit on main whose queue build passed and whose push run has not (yet). */
function queued(w: World, name: string, minutes = 0): string {
  const sha = commit(w, name, false, minutes);
  edit(w, (s) => {
    s.queued = [...(s.queued ?? []), sha];
  });
  return sha;
}

/** main at c3 (c1..c3 pushed 60, 50, 40 minutes ago, all green), staging at c1, seven hours ago: past the pace. */
function world(): World {
  const root = mkdtempSync(join(tmpdir(), "promote-staging-"));
  roots.push(root);
  const w: World = { root, origin: join(root, "origin.git"), work: join(root, "work"), bin: join(root, "bin"), sha: {} };
  mkdirSync(w.bin);
  mkdirSync(join(root, "gh"));
  writeFileSync(join(w.bin, "gh"), FAKE_GH);
  chmodSync(join(w.bin, "gh"), 0o755);
  writeFileSync(
    stateFile(w),
    JSON.stringify({ green: [], created: {}, pushedAt: "", activityFails: false, failReads: [], super: [], issues: [], edits: [], started: [], startFails: false, log: [] } satisfies Gh),
  );
  git(root, "init", "-q", "--bare", "-b", "main", w.origin);
  git(root, "init", "-q", "-b", "main", w.work);
  git(w.work, "remote", "add", "origin", w.origin);
  commit(w, "c1", true, 60);
  git(w.work, "push", "-q", "origin", `${w.sha.c1}:refs/heads/_staging`);
  commit(w, "c2", true, 50);
  commit(w, "c3", true, 40);
  pushedAgo(w, 420);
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
      GH_TOKEN: "x",
      EVENT: event,
      NOW: String(NOW),
      INPUT_SHA: "",
      FAKE_GH_DIR: join(w.root, "gh"),
      ...extra,
    },
  });
  return { status: result.status, text: `${result.stdout}${result.stderr}`, output: readFileSync(output, "utf8") };
}
const ok = (r: Run): Run => {
  expect(r.status, r.text).toBe(0);
  return r;
};

describe("the move", () => {
  it("fast-forwards staging to main's newest green commit once its last move is six hours old", () => {
    const w = world();
    const r = ok(run(w, "schedule"));
    expect(staging(w)).toBe(w.sha.c3);
    expect(r.output).toBe(`moved=true\nsha=${w.sha.c3}\n`);
    expect(r.text).toContain(`Moved _staging from ${w.sha.c1?.slice(0, 12)} to ${w.sha.c3?.slice(0, 12)} (2 commit(s))`);
    // A fast-forward: the old head is in the new one's history.
    expect(git(w.origin, "merge-base", "--is-ancestor", w.sha.c1 as string, "refs/heads/_staging")).toBe("");
  });

  it("#6016 starts the super run's gating half on every commit it moves staging to, and none when it moves nothing", () => {
    const w = world();
    const r = ok(run(w, "schedule"));
    expect(r.output).toContain("moved=true");
    expect(gh(w).started).toEqual([GATING]);
    expect(r.text).toContain(`Started the super run's gating half on _staging (\`${w.sha.c3?.slice(0, 12)}\`).`);
    // Nothing new on main: no move, no run.
    ok(run(w, "workflow_dispatch"));
    expect(gh(w).started).toEqual([GATING]);
    commit(w, "c4");
    expect(ok(run(w, "workflow_dispatch")).output).toContain("moved=true");
    expect(gh(w).started).toEqual([GATING, GATING]);
  });

  it("skips main's newer commits whose CI has not passed", () => {
    const w = world();
    commit(w, "c4", false);
    ok(run(w, "workflow_run"));
    expect(staging(w)).toBe(w.sha.c3);
  });

  it("waits, on the schedule and on a green CI run alike, while its last move is under six hours old", () => {
    const w = world();
    pushedAgo(w, 359);
    for (const event of ["schedule", "workflow_run"]) {
      const r = ok(run(w, event));
      expect(r.output).toBe("");
      expect(r.text).toContain("_staging moved 359 minute(s) ago; it moves again once it is 360 old");
      expect(staging(w)).toBe(w.sha.c1);
    }
    pushedAgo(w, 360);
    expect(ok(run(w, "workflow_run")).output).toContain("moved=true");
    expect(staging(w)).toBe(w.sha.c3);
  });

  it("takes its pace from STAGING_EVERY_MINUTES", () => {
    const w = world();
    pushedAgo(w, 30);
    expect(ok(run(w, "schedule", { STAGING_EVERY_MINUTES: "20" })).output).toContain("moved=true");
  });

  it("moves when when staging was last pushed cannot be read, and says so", () => {
    const w = world();
    pushedAgo(w, 5);
    edit(w, (s) => {
      s.activityFails = true;
    });
    const r = ok(run(w, "schedule"));
    expect(r.text).toContain("::notice::When _staging was last pushed could not be read; moving it now.");
    expect(staging(w)).toBe(w.sha.c3);
  });

  it("moves at once by hand, to the commit named or the newest green one", () => {
    const w = world();
    pushedAgo(w, 1);
    ok(run(w, "workflow_dispatch", { INPUT_SHA: w.sha.c2 as string }));
    expect(staging(w)).toBe(w.sha.c2);
    ok(run(w, "workflow_dispatch"));
    expect(staging(w)).toBe(w.sha.c3);
  });

  it("never moves staging backwards: a commit it already has is a no-op", () => {
    const w = world();
    ok(run(w, "schedule"));
    for (const sha of [w.sha.c3, w.sha.c2] as string[]) {
      const r = ok(run(w, "workflow_dispatch", { INPUT_SHA: sha }));
      expect(r.output).toBe("");
      expect(r.text).toContain("nothing to move");
      expect(staging(w)).toBe(w.sha.c3);
    }
    // A CI run passing again on an old commit makes it the newest green run.
    edit(w, (s) => s.green.push(w.sha.c2 as string));
    ok(run(w, "schedule"));
    expect(staging(w)).toBe(w.sha.c3);
  });
});

// #6039 step 7: a pull request lands through the merge queue, whose build tests the exact commit that
// becomes main's head and ends before main moves; staging took such a commit only once its push run
// ended, 30 to 70 minutes later on 12-08. A green queue build or a green push run now makes a commit
// green, and a commit with neither is never taken. The six-hour pace is the owners' and stays.
describe("#6039 a commit whose merge-queue build passed", () => {
  it("is taken on the push to main, before its push run ends", () => {
    const w = world();
    const c4 = queued(w, "c4");
    const r = ok(run(w, "push"));
    expect(r.output).toBe(`moved=true\nsha=${c4}\n`);
    expect(staging(w)).toBe(c4);
    expect(gh(w).started).toEqual([GATING]);
  });

  it("is taken whichever list holds the newer commit along main", () => {
    // A push run that ended late lists an older commit than the newest queue build, and the other way round.
    const w = world();
    const c4 = commit(w, "c4");
    const c5 = queued(w, "c5");
    ok(run(w, "push"));
    expect(staging(w)).toBe(c5);
    const v = world();
    queued(v, "c4");
    const c5v = commit(v, "c5");
    ok(run(v, "push"));
    expect(staging(v)).toBe(c5v);
    expect(c4).not.toBe(c5);
  });

  it("is never taken with neither run green, nor when its build's pull request never reached main", () => {
    const w = world();
    commit(w, "c4", false);
    git(w.work, "checkout", "-q", "-b", "dropped");
    writeFileSync(join(w.work, "dropped.txt"), "x\n");
    git(w.work, "add", "-A");
    git(w.work, "commit", "-q", "-m", "a queue build whose pull request was taken out");
    git(w.work, "push", "-q", "origin", "dropped");
    const dropped = git(w.work, "rev-parse", "HEAD");
    edit(w, (s) => {
      s.queued = [dropped];
    });
    ok(run(w, "push"));
    expect(staging(w)).toBe(w.sha.c3);
    const r = run(w, "workflow_dispatch", { INPUT_SHA: w.sha.c4 as string });
    expect(r.status).not.toBe(0);
    expect(staging(w)).toBe(w.sha.c3);
  });

  it("keeps the owners' six-hour pace on a push to main, and moves by hand at once", () => {
    const w = world();
    const c4 = queued(w, "c4");
    pushedAgo(w, 30);
    const r = ok(run(w, "push"));
    expect(r.output).toBe("");
    expect(r.text).toContain("_staging moved 30 minute(s) ago; it moves again once it is 360 old");
    expect(staging(w)).toBe(w.sha.c1);
    ok(run(w, "workflow_dispatch", { INPUT_SHA: c4 }));
    expect(staging(w)).toBe(c4);
  });

  it("ends a freeze on a commit pushed after the fix closed the issue, whose queue build passed", () => {
    // The fix's own queue build was created before its merge closed the issue, so `--created` leaves it
    // out and the freeze ends on the fix's push run, or on a later commit's queue build, as here.
    const w = world();
    edit(w, (s) => {
      s.super = [{ status: "completed", conclusion: "failure", headSha: w.sha.c1 as string, updatedAt: ago(100), url: "https://x/run/1" }];
      s.issues = [{ number: 7, title: "CI: daily super run failed", state: "CLOSED", closedAt: ago(20) }];
    });
    queued(w, "fix", 25);
    ok(run(w, "push"));
    expect(staging(w)).toBe(w.sha.c1);
    const next = queued(w, "next", 10);
    const r = ok(run(w, "push"));
    expect(r.text).toContain("after the red run: _staging moves now to test the fix");
    expect(staging(w)).toBe(next);
  });

  // promote-production.test.ts holds that production still takes only a green push run.
});

describe("the freeze: staging holds still while the super run on it is red (the owners' call of 2026-11-10)", () => {
  const GATE = "CI: daily super run failed";
  const URL = "https://github.com/acme/game/actions/runs/9";
  /** A finished super run on staging's commit `sha`, ended `minutes` before NOW (55: before every close below). */
  const finished = (sha: string, conclusion: string, minutes = 55): SuperRun => ({ status: "completed", conclusion, headSha: sha, updatedAt: ago(minutes), url: URL });
  const frozen = (w: World, issues: Issue[] = [{ number: 7, title: GATE, state: "OPEN", closedAt: null }]): void =>
    edit(w, (s) => {
      s.super = [finished(w.sha.c1 as string, "failure")];
      s.issues = issues;
    });

  it("holds on the schedule and on green CI alike while the red run's issue is open, and a manual run moves it all the same", () => {
    const w = world();
    frozen(w);
    for (const event of ["schedule", "workflow_run"]) {
      const r = ok(run(w, event));
      expect(r.output).toBe("");
      expect(r.text).toContain(`_staging holds still: the super run on it ended failure on \`${w.sha.c1?.slice(0, 12)}\` (${URL}), so production waits on a fix: #7. It moves once #7 closes.`);
      expect(staging(w)).toBe(w.sha.c1);
    }
    expect(gh(w).started).toEqual([]);
    ok(run(w, "workflow_dispatch"));
    expect(staging(w)).toBe(w.sha.c3);
  });

  it("moves as ever when the newest finished run passed, a cancelled run newer than it included, or there is none", () => {
    const w = world();
    edit(w, (s) => {
      s.super = [finished(w.sha.c1 as string, "cancelled", 5), finished(w.sha.c1 as string, "success")];
    });
    expect(ok(run(w, "schedule")).output).toContain("moved=true");
    expect(gh(w).started).toEqual([GATING]);
    const fresh = world();
    expect(ok(run(fresh, "schedule")).output).toContain("moved=true");
  });

  it("#6016 reads only runs that ran the gating half: a report-only run, red or under way, holds nothing", () => {
    const w = world();
    edit(w, (s) => {
      s.super = [
        { status: "in_progress", conclusion: null, headSha: w.sha.c1 as string, updatedAt: ago(1), url: URL, displayTitle: "super (report-only)" },
        { ...finished(w.sha.c1 as string, "failure", 5), displayTitle: "super (report-only)" },
        { ...finished(w.sha.c1 as string, "success"), displayTitle: "super (gating)" },
      ];
    });
    expect(ok(run(w, "schedule")).output).toContain("moved=true");
    expect(staging(w)).toBe(w.sha.c3);
    // A red gating run holds, whatever its name says of the halves it ran ("super" is both, from before).
    for (const displayTitle of ["super (gating)", "super (both)", "super"]) {
      const red = world();
      edit(red, (s) => {
        s.super = [{ ...finished(red.sha.c1 as string, "failure"), displayTitle }];
        s.issues = [{ number: 7, title: GATE, state: "OPEN", closedAt: null }];
      });
      expect(ok(run(red, "schedule")).output).toBe("");
      expect(staging(red)).toBe(red.sha.c1);
    }
  });

  it("holds while a super run on staging is under way, even with the red run's issue closed", () => {
    const w = world();
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) }]);
    edit(w, (s) => s.super.unshift({ status: "in_progress", conclusion: null, headSha: w.sha.c1 as string, updatedAt: ago(1), url: URL }));
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("so production waits on a fix, and a super run on _staging is under way.");
    expect(staging(w)).toBe(w.sha.c1);
    expect(gh(w).started).toEqual([]);
  });

  it("once the issue closes after the red run, moves at once to main's newest green commit pushed since and starts the super run on it", () => {
    const w = world();
    // c2 (50 minutes ago) predates the close and may lack the fix; c3 (40) came after it.
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) }]);
    pushedAgo(w, 5);
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain(`#7 closed at ${ago(45)}, after the red run: _staging moves now to test the fix.`);
    expect(r.output).toBe(`moved=true\nsha=${w.sha.c3}\n`);
    expect(staging(w)).toBe(w.sha.c3);
    expect(gh(w).started).toEqual([GATING]);
    expect(r.text).toContain(`Started the super run's gating half on _staging (\`${w.sha.c3?.slice(0, 12)}\`).`);
    // Both lists are asked for the runs since the close: the push runs and the merge-queue builds (#6039).
    expect(gh(w).log).toContain(`run list --workflow ci.yml --branch main --event push --status success --limit 20 --created >=${ago(45)} --json headSha --jq .[].headSha`);
    expect(gh(w).log).toContain(`run list --workflow ci.yml --event merge_group --status success --limit 20 --created >=${ago(45)} --json headSha --jq .[].headSha`);
  });

  it("waits for a green commit pushed after the close, never one from before it", () => {
    const w = world();
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(30) }]);
    expect(ok(run(w, "schedule")).text).toContain(`#7 closed at ${ago(30)}; it moves to main's first commit after that whose CI passes.`);
    expect(staging(w)).toBe(w.sha.c1);
    commit(w, "c4", false, 20);
    ok(run(w, "workflow_run"));
    expect(staging(w)).toBe(w.sha.c1);
    edit(w, (s) => s.green.push(w.sha.c4 as string));
    expect(ok(run(w, "workflow_run")).output).toBe(`moved=true\nsha=${w.sha.c4}\n`);
    expect(staging(w)).toBe(w.sha.c4);
    expect(gh(w).started).toEqual([GATING]);
  });

  it("#4284 moves at once to test the last closed issue's fix when the open issue's red run tested a commit pushed before that close", () => {
    const w = world();
    // #7 closed while a run on c1 still went; it ended red and opened #8.
    frozen(w, [
      { number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) },
      { number: 8, title: GATE, state: "OPEN", closedAt: null },
    ]);
    edit(w, (s) => {
      s.super = [finished(w.sha.c1 as string, "failure", 10)];
    });
    pushedAgo(w, 5);
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain(`#8, but that run tested \`${w.sha.c1?.slice(0, 12)}\`, pushed before #7 closed at ${ago(45)}, so it never tested #7's fix: _staging moves now to test it.`);
    expect(r.output).toBe(`moved=true\nsha=${w.sha.c3}\n`);
    expect(staging(w)).toBe(w.sha.c3);
    expect(gh(w).started).toEqual([GATING]);
    expect(gh(w).log).toContain(`run list --workflow ci.yml --branch main --event push --limit 1 --commit ${w.sha.c1} --created >=${ago(45)} --json headSha --jq .[0].headSha // ""`);
  });

  it("#4284 holds on the open issue when its red run tested a commit pushed after the last close", () => {
    const w = world();
    frozen(w, [
      { number: 7, title: GATE, state: "CLOSED", closedAt: ago(70) },
      { number: 8, title: GATE, state: "OPEN", closedAt: null },
    ]);
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("so production waits on a fix: #8. It moves once #8 closes.");
    expect(r.output).toBe("");
    expect(staging(w)).toBe(w.sha.c1);
    expect(gh(w).started).toEqual([]);
  });

  it("#4284 a red run that never tested the last close's fix waits for a green commit pushed after that close", () => {
    const w = world();
    frozen(w, [
      { number: 7, title: GATE, state: "CLOSED", closedAt: ago(30) },
      { number: 8, title: GATE, state: "OPEN", closedAt: null },
    ]);
    edit(w, (s) => {
      s.super = [finished(w.sha.c1 as string, "failure", 10)];
    });
    expect(ok(run(w, "schedule")).text).toContain(`pushed before #7 closed at ${ago(30)}; it moves to main's first commit after that whose CI passes.`);
    expect(staging(w)).toBe(w.sha.c1);
    commit(w, "c4", true, 20);
    expect(ok(run(w, "workflow_run")).output).toBe(`moved=true\nsha=${w.sha.c4}\n`);
    expect(staging(w)).toBe(w.sha.c4);
    expect(gh(w).started).toEqual([GATING]);
  });

  it("#6011 moves to test the last fix when the red run's commit predates it and no issue is open, and opens none", () => {
    const w = world();
    // #7 closed (45 minutes ago) while a run on c1 (pushed 60 ago) still went. It ended red 10
    // minutes ago, and super.yml's report, which makes the same test, opened no issue for it.
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) }]);
    edit(w, (s) => {
      s.super = [finished(w.sha.c1 as string, "failure", 10)];
    });
    pushedAgo(w, 5);
    const r = ok(run(w, "workflow_run", { REPORT_GRACE_MINUTES: "5" }));
    expect(r.text).toContain(`but that run tested \`${w.sha.c1?.slice(0, 12)}\`, pushed before #7 closed at ${ago(45)}, so it never tested #7's fix and no issue was opened for it: _staging moves now to test it.`);
    expect(r.output).toBe(`moved=true\nsha=${w.sha.c3}\n`);
    expect(staging(w)).toBe(w.sha.c3);
    expect(gh(w).issues).toHaveLength(1);
    expect(gh(w).started).toEqual([GATING]);
  });

  // #8779: staging holds c4, pushed 30 minutes ago and taken on its queue build; its push run never passed.
  const unpassed = (status: string, conclusion: string | null, issues: Issue[]): { w: World; c4: string } => {
    const w = world();
    const c4 = queued(w, "c4", 30);
    git(w.work, "push", "-q", "origin", `${c4}:refs/heads/_staging`);
    commit(w, "c5", true, 20);
    edit(w, (s) => {
      s.pushRuns = { [c4]: { status, conclusion } };
      s.super = [finished(c4, "failure", 20)];
      s.issues = issues;
    });
    return { w, c4 };
  };
  const UNPASSED = [
    ["cancelled", "completed", "cancelled"],
    ["still waiting", "pending", null],
    ["running", "in_progress", null],
    ["failed", "completed", "failure"],
  ] as const;

  it.each(UNPASSED)("#8779 holds on the open issue when the red run's commit was pushed after the last close, its push run %s", (_, status, conclusion) => {
    const { w, c4 } = unpassed(status, conclusion, [
      { number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) },
      { number: 8, title: GATE, state: "OPEN", closedAt: null },
    ]);
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("so production waits on a fix: #8. It moves once #8 closes.");
    expect(staging(w)).toBe(c4);
    expect(gh(w).started).toEqual([]);
  });

  it.each(UNPASSED)("#8779 opens the missing issue for a red run on a commit pushed after the last close, its push run %s", (_, status, conclusion) => {
    const { w, c4 } = unpassed(status, conclusion, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) }]);
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("and no issue was opened for it.");
    expect(gh(w).issues.map((i) => [i.title, i.state])).toEqual([[GATE, "CLOSED"], [GATE, "OPEN"]]);
    expect(staging(w)).toBe(c4);
    expect(gh(w).started).toEqual([]);
  });

  it("#6011 makes that test from the one place super.yml's report makes it", () => {
    const script = readFileSync(SCRIPT, "utf8");
    expect(script).toContain('. "$(dirname "${BASH_SOURCE[0]}")/staging-fix.sh"');
    expect(SUPER).toContain("          . scripts/staging-fix.sh\n");
    expect(script.match(/pushed_since "\$tested" "\$fixed_at"/gu)).toHaveLength(2);
    expect(SUPER).toContain('seen=$(MAIN_BRANCH=$DEFAULT_BRANCH pushed_since "$SHA" "$fixed_at") || seen=unknown');
    // Neither restates it.
    expect(script).not.toMatch(/green --commit "\$tested"/u);
    expect(SUPER.match(/--created/gu)).toBeNull();
  });

  it("starts the super run on a staging that moved since the red run (by hand) with nothing testing it, and holds", () => {
    const w = world();
    frozen(w);
    ok(run(w, "workflow_dispatch", { INPUT_SHA: w.sha.c2 as string }));
    pushedAgo(w, 420);
    const r = ok(run(w, "schedule"));
    expect(r.text).toContain(`_staging has moved since, to \`${w.sha.c2?.slice(0, 12)}\`, and nothing is testing it.`);
    expect(staging(w)).toBe(w.sha.c2);
    // The move by hand started one, which the stand-in never lists, so this run starts another.
    expect(gh(w).started).toEqual([GATING, GATING]);
  });

  it("starts the super run with the bot's token, whose run wakes the promotion when it completes, and with the Actions token when that is refused", () => {
    const w = world();
    ok(run(w, "schedule", { GH_TOKEN: "actions", DISPATCH_TOKEN: "bot" }));
    expect(staging(w)).toBe(w.sha.c3);
    expect(gh(w).started).toEqual([GATING]);
    expect(gh(w).startedAs).toEqual(["bot"]);

    const refused = world();
    edit(refused, (s) => {
      s.refusedTokens = ["bot"];
    });
    const r = ok(run(refused, "schedule", { GH_TOKEN: "actions", DISPATCH_TOKEN: "bot" }));
    expect(gh(refused).started).toEqual([GATING]);
    expect(gh(refused).startedAs).toEqual(["actions"]);
    expect(r.text).toContain("::warning::The bot's token could not start the super run on _staging, so the Actions token did");
    expect(WORKFLOW).toContain("          DISPATCH_TOKEN: ${{ secrets.BOT_GITHUB_TOKEN || github.token }}\n");
  });

  it("a super run that does not start is a warning, and the next run starts it", () => {
    const w = world();
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) }]);
    edit(w, (s) => {
      s.startFails = true;
    });
    const r = ok(run(w, "workflow_run"));
    expect(r.text).toContain("::warning::Could not start the super run on _staging; the next run of this while frozen, or super.yml's daily cron, starts it.");
    expect(staging(w)).toBe(w.sha.c3);
    edit(w, (s) => {
      s.startFails = false;
    });
    ok(run(w, "workflow_run"));
    expect(gh(w).started).toEqual([GATING]);
  });

  it("#6016 starts the whole run on a staging commit whose super.yml has no `halves` input, so a frozen staging is still tested", () => {
    const w = world();
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(45) }]);
    edit(w, (s) => {
      s.noHalves = true;
    });
    const r = ok(run(w, "workflow_run"));
    expect(staging(w)).toBe(w.sha.c3);
    expect(gh(w).started).toEqual(["super.yml --ref _staging"]);
    expect(r.text).toContain(`Started the whole super run (its gating half alone did not start) on _staging (\`${w.sha.c3?.slice(0, 12)}\`).`);
    expect(r.text).not.toContain("::warning::Could not start");
  });

  it("opens the issue a red run's report never opened, once REPORT_GRACE_MINUTES have passed, and hands it to the night bot", () => {
    const w = world();
    // The newest issue closed before the run ended, so it is not this run's.
    frozen(w, [{ number: 7, title: GATE, state: "CLOSED", closedAt: ago(90) }]);
    edit(w, (s) => {
      s.super = [finished(w.sha.c1 as string, "failure", 10)];
    });
    let r = ok(run(w, "schedule"));
    expect(r.text).toContain("and its issue is not open yet.");
    expect(gh(w).issues).toHaveLength(1);
    r = ok(run(w, "schedule", { REPORT_GRACE_MINUTES: "5" }));
    expect(r.text).toContain("and no issue was opened for it.");
    const opened = gh(w).issues[1];
    expect(opened?.title).toBe(GATE);
    expect(opened?.body).toContain(`[The super run](${URL}) on \`_staging\` (\`${w.sha.c1?.slice(0, 7)}\`) failed, and no issue was opened for it`);
    expect(gh(w).edits).toEqual([{ number: opened?.number, assignee: "jgoetzmann-bot", labels: ["bot:build", "priority:high", "difficulty:hard"] }]);
    expect(staging(w)).toBe(w.sha.c1);
    // Open now: it holds on that issue.
    expect(ok(run(w, "schedule")).text).toContain(`It moves once #${opened?.number} closes.`);
    expect(gh(w).edits).toHaveLength(1);
  });

  it("reads the super run's issue by the title super.yml's report gives it", () => {
    const script = readFileSync(SCRIPT, "utf8");
    expect(/: "\$\{GATE_TITLE:=([^}]+)\}"/u.exec(script)?.[1]).toBe(GATE);
    expect(SUPER).toContain(`DAILY_TITLE: "${GATE}"`);
    expect(/: "\$\{BOT_LOGIN:=([^}]+)\}"/u.exec(script)?.[1]).toBe(/BOT_LOGIN: (\S+)/u.exec(SUPER)?.[1]);
  });
});

describe("the hold: staging holds still while a rolled-back deploy's issue is open (#6018)", () => {
  const HOLD = "CI: staging deploy rolled back";

  it("holds on the schedule and on green CI alike, moves by hand all the same, and moves by itself once a person closes it", () => {
    const w = world();
    edit(w, (s) => {
      s.issues = [{ number: 8, title: HOLD, state: "OPEN", closedAt: null }];
    });
    for (const event of ["schedule", "workflow_run"]) {
      const r = ok(run(w, event));
      expect(r.output).toBe("");
      expect(r.text).toContain("_staging holds still: #8 says staging's last deploy rolled back, so _staging and the site differ. It moves once a person closes #8 (or by hand).");
      expect(staging(w)).toBe(w.sha.c1);
    }
    edit(w, (s) => {
      s.issues = [{ number: 8, title: HOLD, state: "CLOSED", closedAt: ago(5) }];
    });
    expect(ok(run(w, "schedule")).output).toContain("moved=true");
    const manual = world();
    edit(manual, (s) => {
      s.issues = [{ number: 8, title: HOLD, state: "OPEN", closedAt: null }];
    });
    expect(ok(run(manual, "workflow_dispatch")).output).toContain("moved=true");
  });

  it("is held only by the issue of that exact title", () => {
    const w = world();
    edit(w, (s) => {
      s.issues = [{ number: 8, title: `Re: ${HOLD}`, state: "OPEN", closedAt: null }];
    });
    expect(ok(run(w, "schedule")).output).toContain("moved=true");
  });
});

describe("what it refuses", () => {
  it("a commit whose CI has not passed, one not on main, and one that is not a commit", () => {
    const w = world();
    const red = commit(w, "c4", false);
    let r = run(w, "workflow_dispatch", { INPUT_SHA: red });
    expect(r.status).not.toBe(0);
    expect(r.text).toContain(`\`${red.slice(0, 12)}\` has no passing CI run: neither its merge-queue build nor its push-to-main run passed.`);

    git(w.work, "checkout", "-q", "-b", "side");
    writeFileSync(join(w.work, "side.txt"), "x\n");
    git(w.work, "add", "-A");
    git(w.work, "commit", "-q", "-m", "side");
    git(w.work, "push", "-q", "origin", "side");
    const side = git(w.work, "rev-parse", "HEAD");
    edit(w, (s) => s.green.push(side));
    r = run(w, "workflow_dispatch", { INPUT_SHA: side });
    expect(r.status).not.toBe(0);
    expect(r.text).toContain(`\`${side.slice(0, 12)}\` is not on main.`);

    r = run(w, "workflow_dispatch", { INPUT_SHA: "abcdef1234" });
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("`abcdef1234` is not a commit.");
    expect(staging(w)).toBe(w.sha.c1);
  });

  it("a staging that holds something main does not, which it leaves for a person", () => {
    const w = world();
    git(w.work, "checkout", "-q", "-b", "hand", w.sha.c1 as string);
    writeFileSync(join(w.work, "hand.txt"), "x\n");
    git(w.work, "add", "-A");
    git(w.work, "commit", "-q", "-m", "by hand");
    git(w.work, "push", "-q", "origin", "hand:_staging");
    const before = staging(w);
    const r = run(w, "schedule");
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("is not an ancestor of");
    expect(staging(w)).toBe(before);
  });

  it("a repository with no staging branch, saying how to make one", () => {
    const w = world();
    git(w.origin, "update-ref", "-d", "refs/heads/_staging");
    const r = run(w, "schedule");
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("The _staging branch does not exist.");
  });

  it("an event it does not know", () => {
    const w = world();
    const r = run(w, "pull_request");
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("does not handle the pull_request event");
  });

  it("a refused fast-forward fails loudly with the push's own error and moves nothing", () => {
    // The `staging` ruleset, or a token without the workflow scope, refuses the push: the job
    // fails with the push's own error, and staging and the super run are untouched.
    const w = world();
    writeFileSync(join(w.origin, "hooks", "pre-receive"), "#!/bin/sh\necho refusing to update >&2\nexit 1\n");
    chmodSync(join(w.origin, "hooks", "pre-receive"), 0o755);
    const r = run(w, "schedule");
    expect(r.status).not.toBe(0);
    expect(r.text).toContain("Could not push");
    expect(r.text).toContain("refusing to update");
    expect(r.output).toBe("");
    expect(staging(w)).toBe(w.sha.c1);
    expect(gh(w).started).toEqual([]);
  });

  it("a transient read failure fails the job naming the lookup, never a silent hold", () => {
    // The freeze's super-run list fails: the job fails naming it, and staging neither moves
    // nor claims to hold still.
    const w = world();
    edit(w, (s) => {
      s.super = [{ status: "completed", conclusion: "failure", headSha: w.sha.c1 as string, updatedAt: ago(55), url: "https://github.com/acme/game/actions/runs/9" }];
      s.issues = [{ number: 7, title: "CI: daily super run failed", state: "OPEN", closedAt: null }];
      s.failReads = ["--workflow super.yml"];
    });
    const held = run(w, "schedule");
    expect(held.status).not.toBe(0);
    expect(held.text).toContain("Could not list super runs on _staging");
    expect(held.output).toBe("");
    expect(held.text).not.toContain("holds still");
    expect(staging(w)).toBe(w.sha.c1);
    expect(gh(w).started).toEqual([]);

    // pushed_since fails on the #4284 branch: the job names the check instead of holding or moving.
    const v = world();
    edit(v, (s) => {
      s.super = [{ status: "completed", conclusion: "failure", headSha: v.sha.c1 as string, updatedAt: ago(10), url: "https://github.com/acme/game/actions/runs/9" }];
      s.issues = [
        { number: 7, title: "CI: daily super run failed", state: "CLOSED", closedAt: ago(45) },
        { number: 8, title: "CI: daily super run failed", state: "OPEN", closedAt: null },
      ];
      s.failReads = ["--commit"];
    });
    const stale = run(v, "workflow_run");
    expect(stale.status).not.toBe(0);
    expect(stale.text).toContain("Could not check whether");
    expect(stale.output).toBe("");
    expect(staging(v)).toBe(v.sha.c1);
    expect(gh(v).started).toEqual([]);

    // The same lookup fails on the #6011 branch (no issue open). Read as "not pushed since", it would
    // move staging to c3. Only pushed_since asks for one run of a commit, so only it fails here.
    const u = world();
    edit(u, (s) => {
      s.super = [{ status: "completed", conclusion: "failure", headSha: u.sha.c1 as string, updatedAt: ago(10), url: "https://github.com/acme/game/actions/runs/9" }];
      s.issues = [{ number: 7, title: "CI: daily super run failed", state: "CLOSED", closedAt: ago(45) }];
      s.failReads = ["--limit 1 --commit"];
    });
    const unread = run(u, "workflow_run");
    expect(unread.status).not.toBe(0);
    expect(unread.text).toContain("Could not check whether");
    expect(unread.output).toBe("");
    expect(staging(u)).toBe(u.sha.c1);
    expect(gh(u).started).toEqual([]);

    // The green-commit list fails with nothing frozen: the job names it instead of reporting
    // that no commit has a passing CI run.
    const g = world();
    edit(g, (s) => {
      s.failReads = ["--workflow ci.yml"];
    });
    const cand = run(g, "schedule");
    expect(cand.status).not.toBe(0);
    expect(cand.text).toContain("Could not list green CI runs");
    expect(cand.text).not.toContain("No commit of main has a passing CI run");
    expect(cand.output).toBe("");
    expect(staging(g)).toBe(g.sha.c1);
  });
});

describe("the workflows", () => {
  it("runs every six hours, on each green push to main and by hand, one at a time", () => {
    expect(WORKFLOW).toMatch(/^ {2}schedule:\n {4}- cron: "5 \*\/6 \* \* \*"\n {2}push:\n {4}branches: \[main\]\n/mu);
    expect(WORKFLOW).toMatch(/^ {2}workflow_run:\n {4}workflows: \[CI\]\n {4}types: \[completed\]\n {4}branches: \[main\]\n/mu);
    expect(WORKFLOW).toContain("(github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.event == 'push')");
    expect(WORKFLOW).toMatch(/^ {6}sha:\n/mu);
    expect(WORKFLOW).toContain('          STAGING_EVERY_MINUTES: "360"\n');
    expect(WORKFLOW).toMatch(/^ {4}concurrency:\n {6}group: promote-staging\n {6}cancel-in-progress: false$/mu);
  });

  it("may start the super run and open an issue, for the freeze", () => {
    expect(WORKFLOW).toMatch(/^ {4}permissions:\n {6}contents: read\n {6}actions: write\n {6}issues: write\n {4}outputs:\n/mu);
  });

  it("pushes with the bot's token, so the push may carry workflow files and starts the deploy", () => {
    expect(WORKFLOW).toContain("          filter: blob:none\n          token: ${{ secrets.BOT_GITHUB_TOKEN || github.token }}\n");
  });

  it("checks out main's history alone, without blobs, well inside the job's time (#7044)", () => {
    // `fetch-depth: 0` fetched every branch and tag, 4:30 to 5:00 of a five-minute job.
    expect(WORKFLOW).not.toContain("fetch-depth: 0");
    expect(WORKFLOW).toContain("          ref: main\n          fetch-depth: 2147483647\n          filter: blob:none\n");
    const promote = WORKFLOW.slice(WORKFLOW.indexOf("\n  promote:\n"), WORKFLOW.indexOf("\n  report:\n"));
    expect(Number(/timeout-minutes: (\d+)/u.exec(promote)?.[1])).toBeGreaterThanOrEqual(10);
  });

  it("hands a failed move to the night bot, never Squishy, and closes it when a move goes through", () => {
    expect(WORKFLOW).toContain('TITLE: "CI: staging promotion failed"');
    expect(WORKFLOW).toContain("BOT_LOGIN: jgoetzmann-bot");
    expect(WORKFLOW).toContain('--add-assignee "$BOT_LOGIN" --add-label "$BOT_QUEUE"');
    // Squishy takes only what a person hands it (#3676).
    expect(WORKFLOW).not.toMatch(/squishy-squooby|squishy:build/u);
    // A timed-out promote job reads `cancelled` (#7044); a superseded run is cancelled whole.
    expect(WORKFLOW).toContain("!cancelled() && needs.promote.outputs.refused != 'true' && needs.promote.result != 'skipped'");
  });

  it("deploys staging on each push of the staging branch, not on main's CI", () => {
    expect(DEPLOY).toMatch(/^on:\n {2}push:\n {4}branches: \[_staging\]\n {2}workflow_dispatch:\n/mu);
    expect(DEPLOY).not.toContain("workflow_run");
    expect(DEPLOY).toContain('compare/$sha..._staging');
  });
});

/** The report job's step, run with a `gh` stand-in that holds one open issue or none. */
const REPORT_GH = String.raw`#!/usr/bin/env node
const fs = require("fs");
const cp = require("child_process");
const file = process.env.REPORT_STATE;
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
st.log.push(argv.join(" "));
fs.writeFileSync(file, JSON.stringify(st));
const at = (name) => argv[argv.indexOf(name) + 1];
function out(data) {
  const r = cp.spawnSync("jq", ["-r", at("--jq")], { input: JSON.stringify(data), encoding: "utf8" });
  if (r.status !== 0) { process.stderr.write(r.stderr); process.exit(1); }
  process.stdout.write(r.stdout);
}
const [a, b, c] = argv;
if (a === "issue" && b === "list") out(st.open ? [{ number: 7, title: "CI: staging promotion failed", updatedAt: st.open }] : []);
else if (a === "api" && b === "repos/acme/game/activity?ref=refs/heads/_staging&per_page=1") out(st.pushed ? [{ timestamp: st.pushed }] : []);
else if (a === "api" && b === "repos/acme/game/actions/runs/77") out({ run_started_at: st.started });
else if (a === "issue" && b === "view") out({ assignees: [] });
else if (a === "issue" && b === "create") process.stdout.write("https://github.com/acme/game/issues/8\n");
else if (a === "issue" && ["close", "comment", "edit"].includes(b) && c) process.stdout.write("");
else { process.stderr.write("report gh: unsupported " + argv.join(" ") + "\n"); process.exit(2); }
`;

interface Report { open?: string; pushed?: string; started: string; promote: string; moved?: string }
function report(c: Report): string[] {
  const start = WORKFLOW.indexOf("        run: |\n", WORKFLOW.indexOf("- name: open, update or close the issue"));
  const body = WORKFLOW.slice(start).split("\n").slice(1)
    .filter((line, i, all) => all.slice(0, i + 1).every((l) => l === "" || l.startsWith("          ")))
    .map((line) => line.slice(10)).join("\n");
  const root = mkdtempSync(join(tmpdir(), "promote-report-"));
  roots.push(root);
  mkdirSync(join(root, "bin"));
  writeFileSync(join(root, "bin", "gh"), REPORT_GH);
  chmodSync(join(root, "bin", "gh"), 0o755);
  writeFileSync(join(root, "step.sh"), body);
  const state = join(root, "state.json");
  writeFileSync(state, JSON.stringify({ ...c, log: [] }));
  const r = spawnSync("bash", [join(root, "step.sh")], {
    encoding: "utf8",
    env: {
      ...process.env, PATH: `${join(root, "bin")}:${process.env.PATH ?? ""}`, REPORT_STATE: state,
      REPO: "acme/game", RUN_URL: "https://github.com/acme/game/actions/runs/77", RUN_ID: "77",
      PROMOTE: c.promote, MOVED: c.moved ?? "", TITLE: "CI: staging promotion failed",
      BOT_LOGIN: "jgoetzmann-bot", BOT_QUEUE: "bot:build",
    },
  });
  expect(r.stderr).toBe("");
  expect(r.status).toBe(0);
  return (JSON.parse(readFileSync(state, "utf8")) as { log: string[] }).log;
}
const writes = (log: string[]): string[] =>
  log.filter((l) => /^issue (close|comment|create|edit)/u.test(l)).map((l) => l.split(" ").slice(0, 3).join(" "));

describe("the report (#7044)", () => {
  const STARTED = "2026-12-13T16:12:26Z";

  it("closes the issue when a run cut off by its time limit had already pushed staging", () => {
    const log = report({ open: "2026-12-13T10:00:00Z", pushed: "2026-12-13T16:17:30Z", started: STARTED, promote: "cancelled" });
    expect(writes(log)).toEqual(["issue close 7"]);
    expect(log.find((l) => l.startsWith("issue close"))).toContain("[This run](https://github.com/acme/game/actions/runs/77) moved staging.");
  });

  it("opens no issue when a run cut off by its time limit had already pushed staging", () => {
    const log = report({ pushed: "2026-12-13T16:17:30Z", started: STARTED, promote: "failure" });
    expect(writes(log)).toEqual([]);
  });

  it("still reports a run that ran out of time before it pushed", () => {
    const log = report({ pushed: "2026-12-13T14:30:00Z", started: STARTED, promote: "cancelled" });
    expect(writes(log)).toEqual(["issue create --repo", "issue edit 8"]);
  });

  it("closes the issue from a run that had nothing to move, once staging moved after the last report", () => {
    const log = report({ open: "2026-12-13T16:17:46Z", pushed: "2026-12-13T18:20:00Z", started: "2026-12-13T18:40:00Z", promote: "success" });
    expect(writes(log)).toEqual(["issue close 7"]);
    expect(log.find((l) => l.startsWith("issue close"))).toContain("Staging moved at 2026-12-13T18:20:00Z, after the last failure reported here");
  });

  it("leaves the issue open while staging has not moved since the last report", () => {
    const log = report({ open: "2026-12-13T16:17:46Z", pushed: "2026-12-13T16:17:30Z", started: "2026-12-13T16:27:00Z", promote: "success" });
    expect(writes(log)).toEqual([]);
  });

  it("closes the issue when its run moved staging", () => {
    const log = report({ open: "2026-12-13T10:00:00Z", pushed: "2026-12-13T16:13:00Z", started: STARTED, promote: "success", moved: "true" });
    expect(writes(log)).toEqual(["issue close 7"]);
  });
});
