// e2e/scripts/restart-server.sh (#6015, #8031): a flake hunt's fresh server. It stops only the process it
// started itself (its pid file names the pid and that process's start time), leaves a pid the system has
// since given to another process alone, and keeps a named hunt's server apart from another's. It runs here
// in a copy of the tree's layout, against a stand-in server that sleeps and a stand-in curl that answers
// /healthz while that server lives.

import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const SCRIPT = join(HERE, "../../../../e2e/scripts/restart-server.sh");
/** The check reads /proc, which only Linux has; CI's runners are Linux. */
const LINUX = process.platform === "linux";
/** Each run waits for the stand-in to answer: a second at most, and a few on a loaded runner. */
const RUN_MS = 30_000;

/** The stand-in server: it writes its pid under the port it was given, then sleeps as that same process. */
const SERVER = `#!/bin/sh
echo $$ >"$FAKE/up-$PORT"
exec sleep 300
`;

/** The stand-in curl: /healthz answers while the server that wrote its port's file still runs. */
const CURL = `#!/bin/sh
for arg; do url=$arg; done
port=\${url#http://localhost:}
port=\${port%%/*}
[ -f "$FAKE/up-$port" ] && kill -0 "$(cat "$FAKE/up-$port")" 2>/dev/null
`;

interface World {
  root: string;
  e2e: string;
  fake: string;
  bin: string;
}

const worlds: World[] = [];
const strangers: ChildProcess[] = [];

function world(): World {
  const root = mkdtempSync(join(tmpdir(), "jackioh-restart-"));
  const e2e = join(root, "e2e");
  const fake = join(root, "fake");
  const bin = join(root, "bin");
  mkdirSync(join(e2e, "scripts"), { recursive: true });
  mkdirSync(join(root, "target/release"), { recursive: true });
  mkdirSync(fake);
  mkdirSync(bin);
  copyFileSync(SCRIPT, join(e2e, "scripts/restart-server.sh"));
  writeFileSync(join(root, "target/release/jackioh-server"), SERVER);
  chmodSync(join(root, "target/release/jackioh-server"), 0o755);
  writeFileSync(join(bin, "curl"), CURL);
  chmodSync(join(bin, "curl"), 0o755);
  const w = { root, e2e, fake, bin };
  worlds.push(w);
  return w;
}

function restart(w: World, env: Record<string, string> = {}): { status: number | null; err: string } {
  const result = spawnSync("sh", [join(w.e2e, "scripts/restart-server.sh")], {
    encoding: "utf8",
    timeout: RUN_MS,
    env: { ...process.env, PATH: `${w.bin}:${process.env.PATH ?? ""}`, FAKE: w.fake, ...env },
  });
  return { status: result.status, err: result.stderr };
}

const pidFile = (w: World, name?: string): string =>
  join(w.e2e, "artifacts/flake-hunt", ...(name === undefined ? [] : ["servers", name]), "server.pid");

const pidIn = (w: World, name?: string): number => Number(readFileSync(pidFile(w, name), "utf8").split(" ")[0]);

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/**
 * Ends `pid` if it still runs. No `alive` check first: a server a test has just killed answers one while it
 * dies, and may be gone by the kill after it, so the kill itself says that it is gone (ESRCH).
 */
function end(pid: number): void {
  try {
    process.kill(pid, "SIGKILL");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "ESRCH") throw error;
  }
}

/** Waits until `pid` has exited (a stopped process can linger a moment as the script's zombie child). */
function gone(pid: number): boolean {
  const until = Date.now() + 5_000;
  while (Date.now() < until) {
    const stat = existsSync(`/proc/${pid}/stat`) ? readFileSync(`/proc/${pid}/stat`, "utf8") : "";
    if (stat === "" || /\) Z /u.test(stat)) return true;
    spawnSync("sleep", ["0.1"]);
  }
  return false;
}

afterEach(() => {
  for (const w of worlds.splice(0)) {
    for (const file of [pidFile(w), pidFile(w, "a"), pidFile(w, "b")]) {
      if (!existsSync(file)) continue;
      const pid = Number(readFileSync(file, "utf8").split(" ")[0]);
      if (pid > 0) end(pid);
    }
    rmSync(w.root, { recursive: true, force: true });
  }
  for (const stranger of strangers.splice(0)) stranger.kill("SIGKILL");
});

describe.runIf(LINUX)("#8031 restart-server.sh stops only the server it started", () => {
  it("replaces the server it started last, and records the new one's start time beside its pid", () => {
    const w = world();
    expect(restart(w, { PORT: "18787" }).status).toBe(0);
    const first = pidIn(w);
    expect(alive(first)).toBe(true);
    expect(readFileSync(pidFile(w), "utf8").trim()).toMatch(/^\d+ \d+$/u);

    expect(restart(w, { PORT: "18787" }).status).toBe(0);
    const second = pidIn(w);
    expect(second).not.toBe(first);
    expect(gone(first), "the first server was stopped").toBe(true);
    expect(alive(second)).toBe(true);
  }, RUN_MS * 2);

  it("leaves alone, and names, a pid the system has given to another process since", () => {
    const w = world();
    const stranger = spawn("sleep", ["300"], { stdio: "ignore" });
    strangers.push(stranger);
    const pid = stranger.pid ?? 0;
    mkdirSync(dirname(pidFile(w)), { recursive: true });
    // The pid this script once wrote, with a start time no live process of that pid has, and the bare pid
    // a pid file held before #8031: neither is stopped, and the hunt goes on with a fresh server.
    for (const held of [`${String(pid)} 1`, String(pid)]) {
      writeFileSync(pidFile(w), `${held}\n`);
      const run = restart(w, { PORT: "18788" });
      expect(run.status, run.err).toBe(0);
      expect(run.err).toContain(`pid ${String(pid)} in artifacts/flake-hunt/server.pid is not this script's server`);
      expect(alive(pid), "the stranger still runs").toBe(true);
      expect(alive(pidIn(w))).toBe(true);
      process.kill(pidIn(w), "SIGKILL");
    }
  }, RUN_MS * 2);

  it("keeps two named hunts' servers apart, each on its own port", () => {
    const w = world();
    expect(restart(w, { HUNT_NAME: "a", PORT: "18801" }).status).toBe(0);
    expect(restart(w, { HUNT_NAME: "b", PORT: "18802" }).status).toBe(0);
    const a = pidIn(w, "a");
    expect(restart(w, { HUNT_NAME: "b", PORT: "18802" }).status).toBe(0);
    expect(alive(a), "hunt a's server outlives hunt b's restart").toBe(true);
    expect(alive(pidIn(w, "b"))).toBe(true);
    expect(existsSync(pidFile(w)), "a named hunt leaves the unnamed pid file alone").toBe(false);
  }, RUN_MS * 3);

  it("refuses a hunt name that is not a plain file name", () => {
    const w = world();
    const run = restart(w, { HUNT_NAME: "../x" });
    expect(run.status).toBe(1);
    expect(run.err).toContain("HUNT_NAME may hold only letters, digits");
  });
});
