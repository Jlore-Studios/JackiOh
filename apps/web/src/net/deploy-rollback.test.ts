// scripts/deploy-rollback.sh (#6018): a deploy whose live check shows the build itself broke the site
// puts back what was live, and one whose check fails otherwise asks a person. Its three commands run
// here against stand-ins for curl, wrangler (through pnpm) and gh that record each call, and the two
// deploy workflows are held to running them around their checks.

import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const SCRIPT = join(ROOT, "scripts/deploy-rollback.sh");
const read = (path: string): string => readFileSync(join(ROOT, path), "utf8");
const STAGING = read(".github/workflows/deploy-staging.yml");
const PRODUCTION = read(".github/workflows/promote-production.yml");

const GIT_CONFIG = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "maintenance.auto=false", "-c", "gc.auto=0"];

const FAKES: Record<string, string> = {
  // GET /api/catalog: the headers go to -D's file, with $FAKE/commit as x-deployed-commit when it exists.
  curl: `#!/bin/bash
echo "curl $*" >> "$FAKE/calls"
headers=""
while [ $# -gt 0 ]; do case $1 in -D) headers=$2; shift 2 ;; *) shift ;; esac; done
[ -f "$FAKE/commit" ] || exit 7
printf 'HTTP/2 200\\r\\nx-deployed-commit: %s\\r\\n\\r\\n' "$(cat "$FAKE/commit")" > "$headers"
`,
  // \`pnpm --dir apps/edge exec wrangler …\`
  pnpm: `#!/bin/bash
echo "pnpm $*" >> "$FAKE/calls"
shift 4
case "$1 $2" in
  "deployments status") cat "$FAKE/deployment.json" ;;
  "containers list") cat "$FAKE/apps.json" ;;
  *) echo "unexpected wrangler $*" >&2; exit 1 ;;
esac
`,
  gh: `#!/usr/bin/env node
const fs = require("fs");
const cp = require("child_process");
const file = process.env.FAKE + "/gh.json";
const st = JSON.parse(fs.readFileSync(file, "utf8"));
const argv = process.argv.slice(2);
const flag = {};
const labels = [];
for (let i = 2; i < argv.length; i++) {
  if (argv[i] === "--label") labels.push(argv[++i]);
  else if (argv[i].startsWith("--")) flag[argv[i]] = argv[++i];
}
const [a, b] = argv;
if (a === "issue" && b === "list") {
  const phrase = /^in:title "(.+)"$/.exec(flag["--search"])[1];
  const data = st.issues.filter((i) => i.state === "open" && i.title.includes(phrase)).map((i) => ({ number: i.number, title: i.title }));
  const r = cp.spawnSync("jq", ["-r", flag["--jq"]], { input: JSON.stringify(data), encoding: "utf8" });
  process.stdout.write(r.stdout);
} else if (a === "issue" && b === "create") {
  const number = 100 + st.issues.length;
  st.issues.push({ number, title: flag["--title"], labels, assignees: (flag["--assignee"] ?? "").split(",").filter(Boolean), state: "open", body: fs.readFileSync(flag["--body-file"], "utf8"), comments: [] });
  process.stdout.write("https://github.com/acme/game/issues/" + number + "\\n");
} else if (a === "issue" && b === "edit") {
  const who = flag["--add-assignee"];
  if ((st.refused ?? []).includes(who)) { process.stderr.write("could not add " + who + "\\n"); process.exit(1); }
  st.issues.find((i) => i.number === Number(argv[2])).assignees.push(who);
} else if (a === "issue" && b === "comment") {
  st.issues.find((i) => i.number === Number(argv[2])).comments.push(fs.readFileSync(flag["--body-file"], "utf8"));
} else { process.stderr.write("fake gh: unsupported " + argv.join(" ") + "\\n"); process.exit(2); }
fs.writeFileSync(file, JSON.stringify(st));
`,
};

interface Issue { number: number; title: string; labels: string[]; assignees: string[]; state: string; body: string; comments: string[] }
interface World { root: string; repo: string; fake: string; bin: string; sha: Record<string, string> }

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function git(w: World, ...args: string[]): string {
  return execFileSync("git", [...GIT_CONFIG, ...args], { cwd: w.repo, encoding: "utf8" }).trim();
}

function commit(w: World, name: string, files: Record<string, string>): string {
  for (const [file, content] of Object.entries(files)) {
    mkdirSync(dirname(join(w.repo, file)), { recursive: true });
    writeFileSync(join(w.repo, file), content);
  }
  git(w, "add", "-A");
  git(w, "commit", "-qm", name);
  const sha = git(w, "rev-parse", "HEAD");
  w.sha[name] = sha;
  return sha;
}

/** A checkout whose `old` was live and whose `new` is deployed, with stand-ins that answer as a live site does. */
function world(): World {
  const root = mkdtempSync(join(tmpdir(), "deploy-rollback-"));
  roots.push(root);
  const w: World = { root, repo: join(root, "repo"), fake: join(root, "fake"), bin: join(root, "bin"), sha: {} };
  for (const dir of [w.repo, w.fake, w.bin]) mkdirSync(dir);
  for (const [name, body] of Object.entries(FAKES)) {
    writeFileSync(join(w.bin, name), body);
    chmodSync(join(w.bin, name), 0o755);
  }
  git(w, "init", "-q");
  commit(w, "old", { "crates/server/migrations/0001_first.sql": "create table a ();\n", "app.txt": "old\n" });
  writeFileSync(join(w.fake, "commit"), w.sha.old as string);
  writeFileSync(join(w.fake, "deployment.json"), JSON.stringify({ id: "d1", versions: [{ version_id: "v-old", percentage: 100 }] }));
  writeFileSync(
    join(w.fake, "apps.json"),
    JSON.stringify([
      { name: "jackioh-staging-server", image: "registry.cloudflare.com/acct/jackioh-server:20261201000000-bbbbbbbbbbbb" },
      { name: "jackioh-server", image: "registry.cloudflare.com/acct/jackioh-server:20261130000000-aaaaaaaaaaaa" },
    ]),
  );
  writeFileSync(join(w.fake, "gh.json"), JSON.stringify({ issues: [] }));
  return w;
}

interface Run { status: number | null; out: string; output: Record<string, string>; calls: string }
function run(w: World, command: string, env: Record<string, string>): Run {
  writeFileSync(join(w.fake, "calls"), "");
  const output = join(w.root, "output");
  writeFileSync(output, "");
  const result = spawnSync("bash", [SCRIPT, command], {
    cwd: w.repo,
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${w.bin}:${process.env.PATH ?? ""}`,
      FAKE: w.fake,
      GITHUB_OUTPUT: output,
      GITHUB_STEP_SUMMARY: "/dev/null",
      ...env,
    },
  });
  const lines = readFileSync(output, "utf8").split("\n").filter((line) => line !== "");
  return {
    status: result.status,
    out: `${result.stdout}${result.stderr}`,
    output: Object.fromEntries(lines.map((line) => [line.slice(0, line.indexOf("=")), line.slice(line.indexOf("=") + 1)])),
    calls: readFileSync(join(w.fake, "calls"), "utf8"),
  };
}
const ok = (r: Run): Run => {
  expect(r.status, r.out).toBe(0);
  return r;
};
const issues = (w: World): Issue[] => (JSON.parse(readFileSync(join(w.fake, "gh.json"), "utf8")) as { issues: Issue[] }).issues;

const RECORD = { SITE: "https://jackioh.example", WORKER: "jackioh", CONTAINER: "jackioh-server" };

describe("record: what is live before the deploy", () => {
  it("names the commit the server reports, the Worker's version, the site's image and the migrations the deploy adds", () => {
    const w = world();
    const deployed = commit(w, "new", { "crates/server/migrations/0002_second.sql": "create table b ();\n", "app.txt": "new\n" });
    edit(w, "deployment.json", { id: "d1", versions: [{ version_id: "v-canary", percentage: 10 }, { version_id: "v-old", percentage: 90 }] });
    const r = ok(run(w, "record", { ...RECORD, NEW: deployed }));
    expect(r.output).toEqual({
      previous: w.sha.old,
      version: "v-old",
      image: "registry.cloudflare.com/acct/jackioh-server:20261130000000-aaaaaaaaaaaa",
      migrations: "crates/server/migrations/0002_second.sql",
    });
    expect(r.calls).toContain("curl -sS -m 120 -D ");
    expect(r.calls).toContain(" https://jackioh.example/api/catalog\n");
    expect(r.calls).toContain("pnpm --dir apps/edge exec wrangler deployments status --name jackioh --json");
    expect(r.calls).not.toContain("CF-Access");
  });

  it("names no migration for a deploy that changes no file under the migrations, or only changes one", () => {
    const w = world();
    const deployed = commit(w, "new", { "app.txt": "new\n", "crates/server/migrations/0001_first.sql": "create table a (x int);\n" });
    expect(ok(run(w, "record", { ...RECORD, NEW: deployed })).output.migrations).toBe("");
  });

  it("asks through Cloudflare Access with the service token when one is given", () => {
    const w = world();
    const deployed = commit(w, "new", { "app.txt": "new\n" });
    const r = ok(run(w, "record", { ...RECORD, NEW: deployed, ACCESS_ID: "id", ACCESS_SECRET: "secret" }));
    expect(r.calls).toContain("-H CF-Access-Client-Id: id -H CF-Access-Client-Secret: secret https://jackioh.example/api/catalog");
  });

  it("records nothing to roll back to when the server reports no commit, and says so", () => {
    const w = world();
    const deployed = commit(w, "new", { "app.txt": "new\n" });
    rmSync(join(w.fake, "commit"));
    const r = ok(run(w, "record", { ...RECORD, NEW: deployed }));
    expect(r.output.previous).toBe("");
    expect(r.output.migrations).toBe("");
    expect(r.out).toContain("::warning::https://jackioh.example/api/catalog reported no commit before the deploy");
  });

  it("says `unknown` for the migrations when the live commit cannot be fetched to compare", () => {
    const w = world();
    const deployed = commit(w, "new", { "app.txt": "new\n" });
    writeFileSync(join(w.fake, "commit"), "0123456789abcdef0123456789abcdef01234567");
    expect(ok(run(w, "record", { ...RECORD, NEW: deployed })).output.migrations).toBe("unknown");
  });

  it("leaves the version and the image empty when wrangler cannot say, and still records the commit", () => {
    const w = world();
    const deployed = commit(w, "new", { "app.txt": "new\n" });
    writeFileSync(join(w.fake, "deployment.json"), "not json");
    writeFileSync(join(w.fake, "apps.json"), "[]");
    const r = ok(run(w, "record", { ...RECORD, NEW: deployed }));
    expect(r.output).toMatchObject({ previous: w.sha.old, version: "", image: "" });
  });
});

function edit(w: World, file: string, data: unknown): void {
  writeFileSync(join(w.fake, file), JSON.stringify(data));
}

describe("decide: whether the build broke the site", () => {
  const OLD = "a".repeat(40);
  const NEW = "b".repeat(40);
  const decide = (env: Record<string, string>): Record<string, string> => ok(run(world(), "decide", { NEW, PREVIOUS: OLD, MIGRATIONS: "", WORKER: "jackioh", ...env })).output;

  it("rolls back when the server never reported the deployed commit at /api/catalog", () => {
    expect(decide({ LIVE: "failure", STATS_BEFORE: "success", STATS_AFTER: "" })).toEqual({
      action: "rollback",
      why: "the server did not report `bbbbbbbbbbbb` at /api/catalog within the deploy's wait",
      version: "v-old",
    });
  });

  it("rolls back when the card statistics loaded before the deploy and not after", () => {
    expect(decide({ LIVE: "success", STATS_BEFORE: "success", STATS_AFTER: "failure" })).toMatchObject({
      action: "rollback",
      why: "the card statistics did not load after the deploy, and did before it",
    });
  });

  it("does not roll back when the card statistics failed before the deploy too: the database's load", () => {
    expect(decide({ LIVE: "success", STATS_BEFORE: "failure", STATS_AFTER: "failure" })).toMatchObject({ action: "database" });
  });

  it("asks a person when the statistics were not checked before the deploy", () => {
    expect(decide({ LIVE: "success", STATS_BEFORE: "skipped", STATS_AFTER: "failure" }).action).toBe("ask");
  });

  it("never rolls back a deploy that carries a migration, nor one with nothing recorded to go back to", () => {
    const migration = decide({ LIVE: "failure", MIGRATIONS: "crates/server/migrations/0002_second.sql" });
    expect(migration.action).toBe("ask");
    expect(migration.why).toContain("the deploy carries a migration (crates/server/migrations/0002_second.sql), and migrations are forward-only");
    expect(decide({ LIVE: "failure", MIGRATIONS: "unknown" }).why).toContain("whether the deploy carries a migration could not be told");
    expect(decide({ LIVE: "failure", PREVIOUS: "" }).why).toContain("no other commit was live before it to roll back to");
    expect(decide({ LIVE: "failure", PREVIOUS: NEW }).action).toBe("ask");
  });

  it("leaves any other failure alone: the page checks, the build and the deploy are a red run as before", () => {
    expect(decide({ LIVE: "skipped", STATS_BEFORE: "success", STATS_AFTER: "skipped" })).toEqual({ action: "none", why: "" });
    expect(decide({ LIVE: "success", STATS_BEFORE: "failure", STATS_AFTER: "success" })).toEqual({ action: "none", why: "" });
  });
});

describe("report: the issue for people", () => {
  const OLD = "a".repeat(40);
  const NEW = "b".repeat(40);
  const REPORT = {
    SITE_NAME: "production",
    BRANCH: "_production",
    PRIORITY: "true",
    ASSIGNEES: "jgoetzmann,MaxGoetzmann",
    RUN_URL: "https://github.com/acme/game/actions/runs/9",
    NEW,
    PREVIOUS: OLD,
    MIGRATIONS: "",
    VERSION_BEFORE: "v-old",
    VERSION_AFTER: "v-new",
    VERSION_ROLLBACK: "v-back",
    IMAGE_BEFORE: "registry.cloudflare.com/acct/jackioh-server:old",
    IMAGE_AFTER: "20261202000000-cccccccccccc",
    IMAGE_ROLLBACK: "20261130000000-aaaaaaaaaaaa",
    STATS_BEFORE_RESULT: "loaded: 120 cards in 2.1s (attempt 1 of 2)",
    STATS_AFTER_RESULT: "did not load in 2 attempts; last: HTTP 500 after 30s, no cards list",
  };

  it("after a rollback opens the hold's issue for people, naming both commits, versions and images and the checks", () => {
    const w = world();
    ok(run(w, "report", { ...REPORT, ACTION: "rollback", WHY: "the card statistics did not load after the deploy, and did before it", ROLLED_BACK: "success" }));
    const [only, ...rest] = issues(w);
    expect(rest).toEqual([]);
    expect(only).toMatchObject({
      title: "CI: production deploy rolled back",
      labels: ["human", "architecture", "priority:high"],
      assignees: ["jgoetzmann", "MaxGoetzmann"],
    });
    const body = only?.body ?? "";
    expect(body).toContain("[The deploy](https://github.com/acme/game/actions/runs/9) put `bbbbbbbbbbbb` live on production, and the card statistics did not load after the deploy, and did before it.");
    expect(body).toContain("So it rolled back: it deployed `aaaaaaaaaaaa`, what was live before, again, and the server reports it (`x-deployed-commit`).");
    expect(body).toContain(`- Deployed: \`${NEW}\`, Worker version \`v-new\`, image \`20261202000000-cccccccccccc\``);
    expect(body).toContain(`- Live before: \`${OLD}\`, Worker version \`v-old\`, image \`registry.cloudflare.com/acct/jackioh-server:old\``);
    expect(body).toContain(`- Rolled back to: \`${OLD}\`, Worker version \`v-back\`, image \`20261130000000-aaaaaaaaaaaa\``);
    expect(body).toContain("- Card statistics before the deploy: loaded: 120 cards in 2.1s (attempt 1 of 2)");
    expect(body).toContain("- Card statistics after the deploy: did not load in 2 attempts; last: HTTP 500 after 30s, no cards list");
    expect(body).toContain("`_production` still holds `bbbbbbbbbbbb`, so the branch and the site now differ, and production's next promotion (scripts/promote-production.sh) is held until this issue is closed.");
  });

  it("says when the rollback did not come up either", () => {
    const w = world();
    ok(run(w, "report", { ...REPORT, ACTION: "rollback", WHY: "x", ROLLED_BACK: "failure" }));
    expect(issues(w)[0]?.body).toContain("but the server did not report it either (the rollback's check: failure). Look at the site now: it may be down.");
  });

  it("comments on the open issue of the same title instead of opening another", () => {
    const w = world();
    ok(run(w, "report", { ...REPORT, ACTION: "rollback", WHY: "x", ROLLED_BACK: "success" }));
    ok(run(w, "report", { ...REPORT, ACTION: "rollback", WHY: "y", ROLLED_BACK: "success" }));
    expect(issues(w)).toHaveLength(1);
    expect(issues(w)[0]?.comments[0]).toContain("live on production, and y.");
  });

  // #6164: the workflows pass HUMAN_ALERT_ASSIGNEES, which may be unset; the issue opens all the same.
  it("#6164 opens the issue unassigned, with a warning, when ASSIGNEES is empty", () => {
    const w = world();
    const r = ok(run(w, "report", { ...REPORT, ASSIGNEES: "", ACTION: "rollback", WHY: "x", ROLLED_BACK: "success" }));
    expect(issues(w).map((issue) => [issue.title, issue.assignees])).toEqual([["CI: production deploy rolled back", []]]);
    expect(r.out).toContain("::warning::HUMAN_ALERT_ASSIGNEES is not set, so #100 waits on a person and names none (#6078)");
  });

  it("#6164 assigns each login on its own, so a refused one leaves the issue and the others", () => {
    const w = world();
    writeFileSync(join(w.fake, "gh.json"), JSON.stringify({ issues: [], refused: ["gone"] }));
    const r = ok(run(w, "report", { ...REPORT, ASSIGNEES: "gone,MaxGoetzmann", ACTION: "ask", WHY: "x" }));
    expect(issues(w)[0]?.assignees).toEqual(["MaxGoetzmann"]);
    expect(r.out).toContain("::warning::could not assign gone to #100");
  });

  it("gives both measurements when the database's load failed, on the issue that holds nothing, and staging's has no priority", () => {
    const w = world();
    ok(run(w, "report", { ...REPORT, SITE_NAME: "staging", BRANCH: "_staging", PRIORITY: "false", ACTION: "database", WHY: "the card statistics did not load before the deploy either", STATS_BEFORE_RESULT: "did not load in 2 attempts; last: HTTP 000 after 30s" }));
    const [only] = issues(w);
    expect(only).toMatchObject({ title: "CI: staging deploy failed its live check", labels: ["human", "architecture"] });
    expect(only?.body).toContain("It did not roll back: the new build stays live.");
    expect(only?.body).toContain("- Card statistics before the deploy: did not load in 2 attempts; last: HTTP 000 after 30s");
    expect(only?.body).toContain("- Card statistics after the deploy: did not load in 2 attempts; last: HTTP 500 after 30s, no cards list");
    expect(only?.body).not.toContain("Rolled back to");
  });

  it("asks a person about a deploy that carries a migration, naming it", () => {
    const w = world();
    ok(run(w, "report", { ...REPORT, ACTION: "ask", WHY: "the deploy carries a migration", MIGRATIONS: "crates/server/migrations/0002_second.sql" }));
    const [only] = issues(w);
    expect(only?.title).toBe("CI: production deploy failed its live check");
    expect(only?.body).toContain("a person decides whether to fix it forward on `main` or roll it back by hand");
    expect(only?.body).toContain("- Migrations the deploy carries: crates/server/migrations/0002_second.sql");
  });

  it("says first when the check was made to fail on purpose, a rehearsal, and nothing of it otherwise", () => {
    const w = world();
    ok(run(w, "report", { ...REPORT, SITE_NAME: "staging", BRANCH: "_staging", PRIORITY: "false", ACTION: "rollback", WHY: "x", ROLLED_BACK: "success", REHEARSAL: "catalog" }));
    expect(issues(w)[0]?.body.startsWith("A rehearsal (`rehearse=catalog`): the check below was made to fail on purpose, and nothing is known to be wrong with the build. Close this once it has been read.\n\n[The deploy]")).toBe(true);
    // The rehearsal deployed an older commit, and the rollback put the branch's head back (#7336).
    expect(issues(w)[0]?.body).toContain("The rehearsal deployed `bbbbbbbbbbbb` on purpose, and the rollback put back what `_staging` holds, so the branch and the site agree again; `_staging` does not move by itself (scripts/promote-staging.sh) until this issue is closed.");
    expect(issues(w)[0]?.body).not.toContain("still holds");
    for (const REHEARSAL of ["none", ""]) {
      const plain = world();
      ok(run(plain, "report", { ...REPORT, ACTION: "rollback", WHY: "x", ROLLED_BACK: "success", REHEARSAL }));
      expect(issues(plain)[0]?.body.startsWith("[The deploy]")).toBe(true);
    }
  });

  it("reads the migrations where the promotion's pull request lists them from", () => {
    const dir = (script: string): string | undefined => /^: "\$\{MIGRATIONS_DIR:=(.+)\}"$/mu.exec(read(`scripts/${script}`))?.[1];
    expect(dir("deploy-rollback.sh")).toBe(dir("promote-production.sh"));
    expect(readdirSync(join(ROOT, dir("deploy-rollback.sh") ?? "")).some((file) => file.endsWith(".sql"))).toBe(true);
  });

  it("names the issue the promotion scripts hold on, for each site", () => {
    for (const [site, script] of [["production", "promote-production.sh"], ["staging", "promote-staging.sh"]] as const) {
      const w = world();
      ok(run(w, "report", { ...REPORT, SITE_NAME: site, ACTION: "rollback", WHY: "x", ROLLED_BACK: "success" }));
      const hold = /^: "\$\{HOLD_TITLE:=(.+)\}"$/mu.exec(read(`scripts/${script}`))?.[1];
      expect(issues(w)[0]?.title).toBe(hold);
    }
  });
});

describe("the deploy workflows (#6018)", () => {
  /** The step named `name` in `workflow`, up to the next step. */
  const step = (workflow: string, name: string): string => {
    const start = workflow.indexOf(`- name: ${name}\n`);
    expect(start, name).toBeGreaterThan(-1);
    const next = workflow.indexOf("\n      - ", start + 1);
    return workflow.slice(start, next === -1 ? undefined : next);
  };

  for (const [site, workflow, container] of [["staging", STAGING, "jackioh-staging-server"], ["production", PRODUCTION, "jackioh-server"]] as const) {
    it(`${site}: records what is live and checks its statistics before the deploy, from the workflow's own copy of the script`, () => {
      const deployed = workflow.indexOf('--var "DEPLOYED_COMMIT:$');
      const record = step(workflow, "what is live before the deploy");
      expect(workflow.indexOf(record)).toBeLessThan(deployed);
      expect(record).toContain("id: before");
      expect(record).toContain(`CONTAINER: ${container}`);
      expect(record).toContain('git show FETCH_HEAD:scripts/deploy-rollback.sh > "$RUNNER_TEMP/deploy-rollback.sh"');
      expect(record).toContain('bash "$RUNNER_TEMP/deploy-rollback.sh" record');
      expect(step(workflow, "the card statistics load, before the deploy")).toContain("continue-on-error: true");
    });

    it(`${site}: decides on a failure after the deploy went live, from the outcomes of its checks`, () => {
      const verdict = step(workflow, "whether the build broke the site");
      expect(verdict).toContain("if: failure() && steps.deploy.outcome == 'success' && steps.before.outcome == 'success'");
      for (const line of ["LIVE: ${{ steps.live.outcome }}", "STATS_BEFORE: ${{ steps.stats_before.outcome }}", "STATS_AFTER: ${{ steps.stats_after.outcome }}"]) {
        expect(verdict).toContain(line);
      }
      expect(workflow.indexOf(verdict)).toBeGreaterThan(workflow.indexOf("uses: ./.github/actions/poll-live"));
      expect(workflow).toMatch(/- name: wait for the server on this commit\n {8}id: live\n/u);
      expect(workflow).toMatch(/- name: the card statistics load\n {8}id: stats_after\n/u);
    });

    it(`${site}: rolls back only on the verdict, deploying the recorded commit again and waiting for the server on it`, () => {
      const rollback = workflow.slice(workflow.indexOf('- name: "roll back: check out what was live"'), workflow.indexOf("- name: say what came of it, on an issue"));
      const steps = rollback.split("\n      - name: ").length;
      expect(rollback.match(/if: failure\(\) && steps\.verdict\.outputs\.action == 'rollback'\n/gu)).toHaveLength(steps);
      expect(rollback).toContain("ref: ${{ steps.before.outputs.previous }}");
      expect(rollback).toContain(`--var "DEPLOYED_COMMIT:$PREVIOUS"`);
      expect(rollback).toContain(`server-image.sh" use ${container}`);
      expect(rollback).toMatch(/uses: \.\/\.github\/actions\/poll-live\n {8}with:\n {10}site: \$\{\{ env\.SITE \}\}\n {10}commit: \$\{\{ steps\.before\.outputs\.previous \}\}\n/u);
      const report = step(workflow, "say what came of it, on an issue");
      expect(report).toContain(`SITE_NAME: ${site}`);
      expect(report).toContain(`BRANCH: _${site}`);
      expect(report).toContain(`PRIORITY: "${site === "production" ? "true" : "false"}"`);
      expect(report).toContain("ROLLED_BACK: ${{ steps.live_back.outcome }}");
      expect(report).toContain('bash "$RUNNER_TEMP/deploy-rollback.sh" report');
    });
  }

  // #6018's acceptance is three dispatches against staging with a check made to fail.
  it("staging alone can rehearse: a dispatch makes the catalog's commit check, or the statistics' check before and after, fail on purpose", () => {
    expect(STAGING).toMatch(/^ {6}rehearse:\n {8}description: [^\n]+\n {8}type: choice\n {8}options: \[none, catalog, stats\]\n {8}default: none\n/mu);
    // A commit no server reports, asked for briefly: the build's verdict.
    expect(STAGING).toContain(`  REHEARSE_COMMIT: "${"0".repeat(40)}"\n`);
    const live = step(STAGING, "wait for the server on this commit");
    expect(live).toContain("commit: ${{ inputs.rehearse == 'catalog' && env.REHEARSE_COMMIT || steps.sha.outputs.sha }}\n");
    expect(live).toContain("seconds: ${{ inputs.rehearse == 'catalog' && env.REHEARSE_SECONDS || env.LIVE_SECONDS }}\n");
    const waits = Number(/^ {2}REHEARSE_SECONDS: "(\d+)"$/mu.exec(STAGING)?.[1]);
    expect(waits).toBeGreaterThan(0);
    expect(waits).toBeLessThan(Number(/^ {2}LIVE_SECONDS: "(\d+)"$/mu.exec(STAGING)?.[1]));
    // A path under /api/ that is no route of the server's, so the Worker answers 404 itself, before and after.
    expect(STAGING).toContain("  REHEARSE_STATS_PATH: /api/rehearse\n");
    const site = "site: ${{ inputs.rehearse == 'stats' && format('{0}{1}', env.SITE, env.REHEARSE_STATS_PATH) || env.SITE }}\n";
    expect(step(STAGING, "the card statistics load, before the deploy")).toContain(site);
    expect(step(STAGING, "the card statistics load")).toContain(site);
    // The rollback waits for what was live as ever, and the issue says it was a rehearsal.
    expect(step(STAGING, '"roll back: wait for the server on that commit"')).toContain("seconds: ${{ env.LIVE_SECONDS }}\n");
    expect(step(STAGING, "say what came of it, on an issue")).toContain("REHEARSAL: ${{ inputs.rehearse }}\n");
    expect(PRODUCTION).not.toMatch(/inputs\.rehearse|REHEARS/u);
  });

  it("may open the issue from staging's deploy too", () => {
    expect(STAGING).toMatch(/^permissions:\n(?: {2}.+\n)* {2}issues: write\n/mu);
    expect(PRODUCTION).toMatch(/^permissions:\n(?: {2}.+\n)* {2}issues: write\n/mu);
  });
});
