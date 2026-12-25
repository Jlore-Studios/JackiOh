// scripts/patches-ship.sh (#6163, #6526): the promotion pull request opens even when the bot's token is
// rate limited once or GitHub answers once with a server error, and two ships from one commit of main never both push. Each case runs the real
// script in a throwaway clone with a JSON-backed `gh` stand-in.

import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it, vi } from "vitest";

vi.setConfig({ testTimeout: 60_000 });

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const SCRIPT = join(ROOT, "scripts/patches-ship.sh");
const WORKFLOW = readFileSync(join(ROOT, ".github/workflows/patches-ship.yml"), "utf8");
const NOW = Date.parse("2026-12-09T12:00:00Z") / 1000;
const REFUSED = "gh: API rate limit exceeded for user ID 1. (HTTP 403)";
const DOWN = "HTTP 504: 504 Gateway Timeout (https://api.github.com/graphql)";

const FAKE_GH = String.raw`#!/usr/bin/env node
const fs = require("fs");
const path = require("path");
const cp = require("child_process");
const file = path.join(process.env.FAKE_GH_DIR, "state.json");
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
const VALUE = new Set(["--state", "--base", "--head", "--json", "--jq", "--title", "--body", "--comment", "-f"]);
const pos = [];
const flag = {};
for (let i = 0; i < argv.length; i++) {
  if (VALUE.has(argv[i])) flag[argv[i]] = argv[++i];
  else pos.push(argv[i]);
}
const call = pos.slice(0, 2).join(" ");
st.log.push(argv.join(" "));
const save = () => fs.writeFileSync(file, JSON.stringify(st));
if ((st.refuse[call] ?? 0) > 0) {
  st.refuse[call] -= 1;
  save();
  process.stderr.write(${JSON.stringify(REFUSED)} + "\n");
  process.exit(1);
}
if ((st.down[call] ?? 0) > 0) {
  st.down[call] -= 1;
  save();
  process.stderr.write(${JSON.stringify(DOWN)} + "\n");
  process.exit(1);
}
save();
function out(data) {
  const r = cp.spawnSync("jq", ["-r", flag["--jq"]], { input: JSON.stringify(data), encoding: "utf8" });
  if (r.status !== 0) { process.stderr.write(r.stderr); process.exit(1); }
  process.stdout.write(r.stdout);
}
if (call === "api rate_limit") {
  out({ resources: st.limits });
} else if (call === "api graphql" && flag["-f"].includes("isInMergeQueue")) {
  const nodes = st.prs.filter((pr) => pr.state === "OPEN").map((pr) => ({
    number: pr.number, headRefName: pr.headRefName, body: pr.body,
    mergeable: "MERGEABLE", isInMergeQueue: false, autoMergeRequest: { enabledAt: "2026-12-09T11:00:00Z" },
    commits: { nodes: [{ commit: { statusCheckRollup: { state: pr.checks ?? "PENDING" } } }] }, ...pr.landing,
  }));
  out({ data: { repository: { pullRequests: { nodes } } } });
} else if (call === "api graphql") {
  out({ data: { viewer: { login: "bot", databaseId: 5 } } });
} else if (call === "pr list") {
  if (flag["--state"] !== "open" || flag["--base"] !== "main") { process.stderr.write("unexpected pr list\n"); process.exit(2); }
  out(st.prs.filter((pr) => pr.state === "OPEN" && (flag["--head"] === undefined || pr.headRefName === flag["--head"])));
} else if (call === "pr create") {
  const number = 100 + st.prs.length;
  const url = "https://github.com/acme/game/pull/" + number;
  st.prs.push({ number, url, headRefName: flag["--head"], title: flag["--title"], body: flag["--body"], state: "OPEN" });
  save();
  process.stdout.write(url + "\n");
} else if (call === "pr merge") {
  if (!argv.includes("--auto") || !argv.includes("--squash")) { process.stderr.write("unexpected pr merge\n"); process.exit(2); }
} else if (call === "pr close") {
  const pr = st.prs.find((p) => p.number === Number(pos[2]));
  pr.state = "CLOSED";
  pr.closeComment = flag["--comment"];
  save();
} else { process.stderr.write("fake gh: unsupported " + argv.join(" ") + "\n"); process.exit(2); }
`;

// Records each wait instead of sleeping.
const FAKE_SLEEP = `#!/bin/sh\necho "$1" >> "$FAKE_GH_DIR/slept"\n`;

interface Pr { number: number; url: string; headRefName: string; title?: string; body: string; state: string; closeComment?: string; checks?: string | undefined; landing?: Record<string, unknown> | undefined }
interface Limit { remaining: number; reset: number }
interface Gh { log: string[]; prs: Pr[]; refuse: Record<string, number>; down: Record<string, number>; limits: { core: Limit; graphql: Limit } }
interface World { root: string; origin: string; bin: string; main: string }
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
const slept = (w: World): string[] => {
  try {
    return readFileSync(join(w.root, "gh", "slept"), "utf8").trim().split("\n");
  } catch {
    return [];
  }
};
const heads = (w: World): string[] =>
  git(w.origin, "for-each-ref", "--format=%(refname:short)", "refs/heads/").split("\n").filter(Boolean).sort();
const calls = (w: World, call: string): string[] => gh(w).log.filter((line) => line.startsWith(call));

/** main with one pending fragment, and no promotion open. */
function world(): World {
  const root = mkdtempSync(join(tmpdir(), "patches-ship-"));
  roots.push(root);
  const w: World = { root, origin: join(root, "origin.git"), bin: join(root, "bin"), main: "" };
  mkdirSync(w.bin);
  mkdirSync(join(root, "gh"));
  writeFileSync(join(w.bin, "gh"), FAKE_GH);
  writeFileSync(join(w.bin, "fake-sleep"), FAKE_SLEEP);
  chmodSync(join(w.bin, "gh"), 0o755);
  chmodSync(join(w.bin, "fake-sleep"), 0o755);
  const fresh: Limit = { remaining: 5000, reset: NOW + 3600 };
  writeFileSync(stateFile(w), JSON.stringify({ log: [], prs: [], refuse: {}, down: {}, limits: { core: fresh, graphql: fresh } } satisfies Gh));
  const work = join(root, "seed");
  git(root, "init", "-q", "--bare", "-b", "main", w.origin);
  git(root, "init", "-q", "-b", "main", work);
  git(work, "remote", "add", "origin", w.origin);
  writeFileSync(join(work, "patches.json"), "[]\n");
  writeFileSync(join(work, "pending.json"), "{}\n");
  git(work, "add", "-A");
  git(work, "commit", "-q", "-m", "a fragment");
  git(work, "push", "-q", "origin", "main");
  w.main = git(work, "rev-parse", "HEAD");
  return w;
}

/** A promotion some earlier ship opened from `branch`, holding `content`, pushed on top of main. */
function pushed(w: World, branch: string, content: string, open = true): void {
  const work = join(w.root, `pushed-${branch.replaceAll("/", "-")}`);
  git(w.root, "clone", "-q", w.origin, work);
  writeFileSync(join(work, "patches.json"), content);
  git(work, "rm", "-q", "pending.json");
  git(work, "commit", "-q", "-am", "an earlier ship");
  git(work, "push", "-q", "origin", `HEAD:refs/heads/${branch}`);
  if (!open) return;
  edit(w, (s) => {
    const number = 100 + s.prs.length;
    s.prs.push({ number, url: `https://github.com/acme/game/pull/${number}`, headRefName: branch, body: "", state: "OPEN" });
  });
}

interface Run { status: number | null; text: string }
let runs = 0;
/** The ship job's last step, in a fresh clone of main whose `patches ship` wrote `content`. */
function ship(w: World, content = '["v0.9.1"]\n', mode = "open", event = "push"): Run {
  const runner = join(w.root, `runner-${++runs}`);
  const temp = join(w.root, `temp-${runs}`);
  mkdirSync(temp);
  git(w.root, "clone", "-q", w.origin, runner);
  writeFileSync(join(temp, "ship.log"), "patches ship: shipped v0.9.1\n");
  writeFileSync(join(runner, "patches.json"), content);
  rmSync(join(runner, "pending.json"));
  const result = spawnSync("bash", [SCRIPT, mode], {
    cwd: runner,
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${w.bin}:${process.env.PATH ?? ""}`,
      GH_TOKEN: "x",
      RUNNER_TEMP: temp,
      CUT_MODE: "",
      EVENT: event,
      GITHUB_REPOSITORY: "acme/game",
      GITHUB_RUN_ID: String(4000 + runs),
      GITHUB_STEP_SUMMARY: "/dev/null",
      NOW: String(NOW),
      SLEEP: join(w.bin, "fake-sleep"),
      FAKE_GH_DIR: join(w.root, "gh"),
    },
  });
  return { status: result.status, text: `${result.stdout}${result.stderr}` };
}
const ok = (r: Run): Run => {
  expect(r.status, r.text).toBe(0);
  return r;
};
/** `git rev-parse --short`, as the script names it: seven characters in a repository this small. */
const branchOf = (w: World): string => `patches/ship-${git(w.origin, "rev-parse", "--short", w.main)}`;

describe("the promotion", () => {
  it("pushes patches/ship-<sha>, opens its pull request with auto-merge, and closes the one it supersedes", () => {
    const w = world();
    pushed(w, "patches/ship-0123456789", '["v0.9.0"]\n');
    ok(ship(w));
    expect(heads(w)).toEqual(["main", branchOf(w)]);
    const prs = gh(w).prs;
    expect(prs.map((pr) => [pr.headRefName, pr.state])).toEqual([["patches/ship-0123456789", "CLOSED"], [branchOf(w), "OPEN"]]);
    expect(prs[1]?.body).toContain(`pending on main at ${w.main}`);
    expect(prs[0]?.closeComment).toBe(`Superseded by ${prs[1]?.url}, which ships everything this one did from a newer main.`);
    expect(calls(w, "pr merge")).toEqual([`pr merge ${prs[1]?.url} --auto --squash`]);
  });

  it("#6163 deletes a superseded branch with git, which spends no API call", () => {
    const w = world();
    pushed(w, "patches/ship-0123456789", '["v0.9.0"]\n');
    ok(ship(w));
    expect(gh(w).log.some((line) => line.includes("--delete-branch"))).toBe(false);
    expect(heads(w)).not.toContain("patches/ship-0123456789");
  });

  it("commits nothing and opens nothing when nothing is pending", () => {
    const w = world();
    const runner = join(w.root, "idle");
    git(w.root, "clone", "-q", w.origin, runner);
    const r = spawnSync("bash", [SCRIPT, "open"], { cwd: runner, encoding: "utf8", env: { ...process.env, PATH: `${w.bin}:${process.env.PATH ?? ""}`, FAKE_GH_DIR: join(w.root, "gh") } });
    expect(r.status, r.stderr).toBe(0);
    expect(r.stdout).toContain("no promotion to open");
    expect(gh(w).log).toEqual([]);
  });
});

describe("#9193 a promotion that is landing", () => {
  /** What `leave` prints with one promotion open, its checks still running and set to merge itself unless `pr` says not. */
  const leaves = (pr: Partial<Pr>, event = "push"): string => {
    const w = world();
    edit(w, (s) => {
      s.prs.push({ number: 9, url: "u", headRefName: "patches/ship-0123456789", body: "", state: "OPEN", ...pr });
    });
    return ok(ship(w, undefined, "leave", event)).text.trim();
  };

  it("is left to land by a push while it can still merge itself, or from the merge queue", () => {
    expect(leaves({})).toBe("true");
    expect(leaves({ checks: "SUCCESS" })).toBe("true");
    expect(leaves({ landing: { isInMergeQueue: true, autoMergeRequest: null } })).toBe("true");
    expect(leaves({ landing: { mergeable: "UNKNOWN" } })).toBe("true");
  });

  it("is superseded with a check red, in conflict, or not set to merge", () => {
    expect(leaves({ checks: "FAILURE" })).toBe("");
    expect(leaves({ checks: "ERROR" })).toBe("");
    expect(leaves({ landing: { mergeable: "CONFLICTING" } })).toBe("");
    expect(leaves({ landing: { autoMergeRequest: null } })).toBe("");
  });

  it("is superseded by a run by hand, and by the day's cut unless it carries one", () => {
    const cut = { body: "x <!-- patches-cut: production -->" };
    expect(leaves({}, "workflow_dispatch")).toBe("");
    expect(leaves(cut, "workflow_dispatch")).toBe("");
    expect(leaves({}, "schedule")).toBe("");
    expect(leaves(cut, "schedule")).toBe("true");
  });

  it("is only a promotion: another open pull request, or none, leaves nothing", () => {
    expect(leaves({ headRefName: "claude/issue-1" })).toBe("");
    expect(leaves({ state: "CLOSED" })).toBe("");
  });

  it("is superseded when GitHub does not say what is open, so a failed read never stops a ship", () => {
    const w = world();
    pushed(w, "patches/ship-0123456789", '["v0.9.0"]\n');
    edit(w, (s) => {
      s.down["api graphql"] = 2;
    });
    const r = ok(ship(w, undefined, "leave"));
    expect(r.text).toContain("could not read the open promotions");
    expect(r.text.split("\n")).not.toContain("true");
  });

  it("skips every later step of the ship job but the report of a failure", () => {
    const job = WORKFLOW.slice(WORKFLOW.indexOf("id: landing"), WORKFLOW.indexOf("- name: report a refused promotion"));
    const later = job.split(/\n {6}- /).slice(1);
    expect(later).toHaveLength(4);
    for (const step of later) expect(step).toContain("if: steps.landing.outputs.leave != 'true'");
  });
});

describe("#6163 the bot's rate limit", () => {
  it("waits for the spent limit's reset and tries the refused call once more", () => {
    const w = world();
    edit(w, (s) => {
      s.refuse["pr create"] = 1;
      s.limits.graphql = { remaining: 0, reset: NOW + 600 };
    });
    const r = ok(ship(w));
    expect(slept(w)).toEqual(["605"]);
    expect(r.text).toContain("waiting 605s for its reset, then trying once more");
    expect(calls(w, "pr create")).toHaveLength(2);
    expect(gh(w).prs.map((pr) => pr.state)).toEqual(["OPEN"]);
  });

  it("fails when the second try is refused too, after one wait", () => {
    const w = world();
    edit(w, (s) => {
      s.refuse["pr close"] = 2;
      s.limits.core = { remaining: 0, reset: NOW + 120 };
    });
    pushed(w, "patches/ship-0123456789", '["v0.9.0"]\n');
    const r = ship(w);
    expect(r.status).not.toBe(0);
    expect(r.text).toContain(REFUSED);
    expect(slept(w)).toEqual(["125"]);
    expect(calls(w, "pr close")).toHaveLength(2);
  });

  it("waits a minute for a secondary limit, which spends no limit, and at most the hour and change", () => {
    const w = world();
    edit(w, (s) => {
      s.refuse["api graphql"] = 1;
    });
    ok(ship(w));
    expect(slept(w)).toEqual(["60"]);
    const far = world();
    edit(far, (s) => {
      s.refuse["pr merge"] = 1;
      s.limits.core = { remaining: 0, reset: NOW + 86_400 };
    });
    ok(ship(far));
    expect(slept(far)).toEqual(["3900"]);
  });

  it("reads the cut mode an open promotion carries, once more after a refusal", () => {
    const w = world();
    edit(w, (s) => {
      s.refuse["pr list"] = 1;
      s.prs.push({ number: 9, url: "u", headRefName: "patches/ship-0123456789-cut", body: "x <!-- patches-cut: production -->", state: "OPEN" });
    });
    const r = ok(ship(w, undefined, "cut-mode"));
    expect(r.text.split("\n")).toContain("production");
    expect(slept(w)).toEqual(["60"]);
  });

  it("is in no other call of the ship job: the workflow runs the script for both", () => {
    expect(WORKFLOW).toContain("mode=$(bash scripts/patches-ship.sh cut-mode)");
    expect(WORKFLOW).toContain("run: bash scripts/patches-ship.sh open");
    expect(WORKFLOW).not.toContain("gh pr create");
    expect(WORKFLOW).not.toContain("--delete-branch");
  });
});

describe("#6526 a GitHub server error", () => {
  it("waits a few seconds and tries the call once more, as the 504 on 2026-12-11's cut would have", () => {
    const w = world();
    edit(w, (s) => {
      s.down["pr list"] = 1;
      s.prs.push({ number: 9, url: "u", headRefName: "patches/ship-0123456789-cut", body: "x <!-- patches-cut: production -->", state: "OPEN" });
    });
    const r = ok(ship(w, undefined, "cut-mode"));
    expect(r.text.split("\n")).toContain("production");
    expect(r.text).toContain("with a server error; waiting 10s, then trying once more");
    expect(slept(w)).toEqual(["10"]);
    expect(calls(w, "pr list")).toHaveLength(2);
  });

  it("fails when the second try errors too, after one wait", () => {
    const w = world();
    edit(w, (s) => {
      s.down["pr create"] = 2;
    });
    const r = ship(w);
    expect(r.status).not.toBe(0);
    expect(r.text).toContain(DOWN);
    expect(slept(w)).toEqual(["10"]);
    expect(calls(w, "pr create")).toHaveLength(2);
  });
});

describe("#6163 two ships from one commit of main", () => {
  it("the second pushes nothing and opens no second pull request when the first's promotion is the same", () => {
    const w = world();
    ok(ship(w));
    const first = git(w.origin, "rev-parse", `refs/heads/${branchOf(w)}`);
    const r = ok(ship(w));
    expect(r.text).toContain("with this same promotion already; pushing nothing");
    expect(git(w.origin, "rev-parse", `refs/heads/${branchOf(w)}`)).toBe(first);
    expect(calls(w, "pr create")).toHaveLength(1);
    expect(gh(w).prs.map((pr) => pr.state)).toEqual(["OPEN"]);
  });

  it("the second opens the pull request the first pushed and never opened", () => {
    const w = world();
    pushed(w, branchOf(w), '["v0.9.1"]\n', false);
    const first = git(w.origin, "rev-parse", `refs/heads/${branchOf(w)}`);
    ok(ship(w));
    expect(git(w.origin, "rev-parse", `refs/heads/${branchOf(w)}`)).toBe(first);
    expect(gh(w).prs.map((pr) => [pr.headRefName, pr.state])).toEqual([[branchOf(w), "OPEN"]]);
  });

  it("the second goes up under a name of its own when its promotion differs, and supersedes the first", () => {
    const w = world();
    ok(ship(w));
    ok(ship(w, '["v0.9.1", "v0.9.2"]\n'));
    const own = `${branchOf(w)}-${4000 + runs}`;
    expect(heads(w)).toEqual(["main", own]);
    expect(gh(w).prs.map((pr) => [pr.headRefName, pr.state])).toEqual([[branchOf(w), "CLOSED"], [own, "OPEN"]]);
  });
});
