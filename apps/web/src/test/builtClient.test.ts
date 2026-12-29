// @vitest-environment node
// #3499: the tests that read the built client run in CI, on the client it builds, and none can skip there unseen.
// #9618 took the build away from the shards that ran them, and nothing failed.

import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it, onTestFinished } from "vitest";

import { files } from "./sourceFiles.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const WEB = join(HERE, "../..");
const CI = readFileSync(join(WEB, "../../.github/workflows/ci.yml"), "utf8");

const TESTS = [".test.ts", ".test.tsx"]
  .flatMap((ending) => files(join(WEB, "src"), ending))
  .map((path): [string, string] => [relative(WEB, path).replaceAll("\\", "/"), readFileSync(path, "utf8")]);

/** The tests that read the build, by their import of its helper. */
const READERS = TESTS.filter(([, text]) => /from\s+"[^"]*\/builtClient\.ts"/u.test(text)).map(([path]) => path);

/** One job of ci.yml, its comments left out. */
function job(name: string): string {
  const lines = CI.split("\n");
  const start = lines.indexOf(`  ${name}:`);
  if (start < 0) throw new Error(`ci.yml has no job ${name}`);
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => /^ {2}[a-z]/u.test(line));
  return (end < 0 ? rest : rest.slice(0, end)).filter((line) => !line.trimStart().startsWith("#")).join("\n");
}

describe("#3499 the tests of the built client", () => {
  it("run in ci.yml's web-build, after its build and against it, and not in the shards, which have none", () => {
    expect(READERS).toContain("src/net/first-load.test.ts");
    expect(READERS).toContain("src/net/check-assets.test.ts");
    const steps = job("web-build").split("\n      - ");
    const build = steps.findIndex((step) => step.includes("vite build --mode development"));
    const run = steps.findIndex((step) => step.includes("vitest run"));
    expect(build).toBeGreaterThan(0);
    expect(run).toBeGreaterThan(build);
    const step = steps[run] ?? "";
    expect(step).toContain('JACKIOH_BUILT_CLIENT: "1"');
    expect(step).toContain("set -o pipefail");
    // Whenever the shards run, and a red run fails the job, which `web` requires.
    expect(step.split("\n").map((line) => line.trim())).toContain("if: ${{ needs.changes.outputs.web == 'true' }}");
    expect(step).not.toContain("continue-on-error");
    expect(job("web")).toContain('test "$BUILD" = success');
    const shards = job("web-unit");
    for (const reader of READERS) {
      expect(step, `web-build runs ${reader}`).toContain(` ${reader}`);
      expect(shards, `the shards leave out ${reader}`).toContain(`--exclude '**/${reader}'`);
    }
  });

  it("reach the build through builtClient.ts alone: no other test skips itself on a missing file", () => {
    expect(TESTS.length).toBeGreaterThan(100);
    const skips = TESTS.filter(([, text]) => /\b(?:skipIf|runIf)\([^)]*existsSync/u.test(text)).map(([path]) => path);
    expect(skips).toEqual([]);
  });

  it("fail where CI promised a build and there is none, and skip where nothing did", () => {
    const web = mkdtempSync(join(tmpdir(), "built-client-"));
    onTestFinished(() => rmSync(web, { recursive: true, force: true }));
    mkdirSync(join(web, "src/test"), { recursive: true });
    cpSync(join(HERE, "builtClient.ts"), join(web, "src/test/builtClient.ts"));
    writeFileSync(join(web, "package.json"), '{"type":"module"}');
    writeFileSync(join(web, "ask.ts"), 'import { NO_BUILD } from "./src/test/builtClient.ts";\nconsole.log(NO_BUILD);\n');
    const ask = (promised: string): { status: number | null; stdout: string; stderr: string } =>
      spawnSync(process.execPath, ["--experimental-strip-types", "--no-warnings", join(web, "ask.ts")], {
        encoding: "utf8",
        env: { ...process.env, JACKIOH_BUILT_CLIENT: promised },
      });
    expect(ask("").stdout.trim()).toBe("true");
    const missing = ask("1");
    expect(missing.status).not.toBe(0);
    expect(missing.stderr).toContain("asks for a built client");
    mkdirSync(join(web, "dist"));
    writeFileSync(join(web, "dist/index.html"), "<!doctype html>");
    expect(ask("1").stdout.trim()).toBe("false");
  });
});
