// @vitest-environment node
// eslint.config.js's `no-restricted-*` bans, linted as they are in force (#6030). In a flat config a later
// block's options for a rule replace an earlier block's, so a block that sets a rule for files another
// block already bans in drops that block's entries silently: #4016's raw-HTML block did that to #4013's
// `Math.random` ban in every non-test file it was written for. Here every entry of every such block is
// broken by a one-line fixture under each probe path the block names, and its message must come back; a
// block naming only listed files (an allowlist) is in force alone there, as the last block wins.

import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { ESLint, type Linter } from "eslint";
import { beforeAll, describe, expect, it } from "vitest";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");

// A new non-test file in each app and each extension the blocks' globs name, the tests the ones that skip
// tests leave out, and e2e's specs. A block that matches none of these fails the coverage test below.
const GLOB_PROBES = [
  "apps/web/src/game/zz-probe.ts",
  "apps/web/src/game/zz-probe.tsx",
  "apps/web/src/game/zz-probe.js",
  "apps/web/src/game/zz-probe.test.ts",
  "apps/web/src/game/zz-probe.test.tsx",
  "apps/edge/src/zz-probe.ts",
  "apps/edge/src/zz-probe.tsx",
  "apps/admin/src/zz-probe.ts",
  "apps/admin/src/zz-probe.tsx",
  "apps/admin/src/zz-probe.test.ts",
  "e2e/cypress/e2e/zz-probe.cy.ts",
  "e2e/cypress/component/zz-probe.cy.tsx",
];

type Entry = { message: string; object?: string; property?: string; selector?: string };
type Fixture = { code: string; jsx?: boolean };

// `no-restricted-syntax` selectors have no generic fixture: each one's line, by its message's start. An
// entry with none fails the test, so a new ban brings its fixture.
const SYNTAX_FIXTURES: [string, Fixture][] = [
  ["No translated sentence in React state", { code: 'setError(t("x"));\n' }],
  ["No raw HTML in JSX", { code: 'export const x = <div dangerouslySetInnerHTML={{ __html: "" }} />;\n', jsx: true }],
  ["No innerHTML assignment", { code: 'el.innerHTML = "";\n' }],
  ["No outerHTML assignment", { code: 'el.outerHTML = "";\n' }],
  ["No new Function", { code: 'new Function("");\n' }],
  ["No real-time wait in a web test", { code: "new Promise((r) => setTimeout(r, 10));\n" }],
  ["No copied deckable filter in a spec", { code: 'x.includes("Token");\n' }],
  ["No focused tests", { code: 'it.only("probe", () => {});\n' }],
  ["No direct screenshot in a spec", { code: 'cy.screenshot("x");\n' }],
];

function fixtureFor(rule: string, entry: Entry): Fixture {
  if (rule === "no-restricted-properties" && entry.property) {
    return { code: `${entry.object ?? "el"}.${entry.property}();\n` };
  }
  if (rule === "no-restricted-syntax") {
    const found = SYNTAX_FIXTURES.find(([start]) => entry.message.startsWith(start));
    if (found) return found[1];
  }
  throw new Error(`no fixture for ${rule} entry ${JSON.stringify(entry)}: add one to eslint-config.test.ts`);
}

type Ban = { rule: string; entries: Entry[]; block: Linter.Config; literal: boolean };

let bans: Ban[] = [];
let eslint: ESLint;

function isGlob(path: string): boolean {
  return /[*?{[]/.test(path);
}

// Whether `block` names `path`, asked of ESLint itself: a config of the block's files and ignores alone.
async function names(block: Linter.Config, path: string): Promise<boolean> {
  const probe = new ESLint({
    cwd: ROOT,
    overrideConfigFile: true,
    overrideConfig: [
      { files: block.files, ...(block.ignores ? { ignores: block.ignores } : {}), rules: { "no-debugger": "error" } },
    ],
  });
  const config = (await probe.calculateConfigForFile(join(ROOT, path))) as Linter.Config | undefined;
  return config?.rules?.["no-debugger"] !== undefined;
}

// `no-restricted-properties` prefixes its own words and drops the message's last full stop.
async function reported(fixture: Fixture, path: string, rule: string, message: string): Promise<boolean> {
  const [result] = await eslint.lintText(fixture.code, { filePath: join(ROOT, path) });
  const words = message.replace(/\.$/, "");
  return result!.messages.some((m) => m.ruleId === rule && m.message.includes(words));
}

beforeAll(async () => {
  eslint = new ESLint({ cwd: ROOT });
  const configUrl = pathToFileURL(join(ROOT, "eslint.config.js")).href;
  const config = ((await import(/* @vite-ignore */ configUrl)) as { default: Linter.Config[] }).default;
  bans = config.flatMap((block) =>
    Object.entries(block.rules ?? {})
      .filter(([rule, setting]) => /^no-restricted-/.test(rule) && Array.isArray(setting))
      .map(([rule, setting]) => ({
        rule,
        entries: (setting as unknown[]).slice(1) as Entry[],
        block,
        literal: (block.files ?? []).every((f) => typeof f === "string" && !isGlob(f)),
      })),
  );
});

describe("eslint.config.js's no-restricted-* bans (#6030)", () => {
  it("finds the bans it checks, Math.random's among them", () => {
    const messages = bans.flatMap((b) => b.entries.map((e) => e.message));
    expect(messages.some((m) => m.startsWith("Nothing unguessable uses Math.random"))).toBe(true);
    expect(messages.some((m) => m.startsWith("No insertAdjacentHTML"))).toBe(true);
  });

  it("probes every ban's block under at least one path it names", async () => {
    for (const ban of bans) {
      const paths = ban.literal ? (ban.block.files as string[]) : GLOB_PROBES;
      const named = await Promise.all(paths.map((p) => names(ban.block, p)));
      expect(named.some(Boolean), `no probe path for the block holding ${ban.entries[0]?.message}`).toBe(true);
    }
  });

  it("reports every entry under every probe path its block names, unless a listed file's later block drops it", async () => {
    const literalPaths = bans.filter((b) => b.literal).flatMap((b) => b.block.files as string[]);
    const failures: string[] = [];
    for (const path of [...GLOB_PROBES, ...literalPaths]) {
      for (const rule of new Set(bans.map((b) => b.rule))) {
        const matching: Ban[] = [];
        for (const ban of bans.filter((b) => b.rule === rule)) {
          if (await names(ban.block, path)) matching.push(ban);
        }
        if (matching.length === 0) continue;
        // A glob block adds to what earlier ones ban; a block of listed files is all that is banned there.
        const last = matching[matching.length - 1]!;
        const expected = literalPaths.includes(path) && last.literal ? last.entries : matching.flatMap((b) => b.entries);
        const all = matching.flatMap((b) => b.entries);
        for (const entry of all.filter((e, i) => all.findIndex((f) => f.message === e.message) === i)) {
          const fixture = fixtureFor(rule, entry);
          if (fixture.jsx && !path.endsWith(".tsx")) continue;
          const want = expected.some((e) => e.message === entry.message);
          if ((await reported(fixture, path, rule, entry.message)) !== want) {
            failures.push(`${path}: ${rule} "${entry.message}" ${want ? "not reported" : "reported"}`);
          }
        }
      }
    }
    expect(failures).toEqual([]);
  }, 120_000);
});

describe("R711000 a translated sentence kept in React state (#6399)", () => {
  const PATH = "apps/web/src/game/zz-probe.ts";
  const MESSAGE = "No translated sentence in React state";

  async function hits(code: string): Promise<boolean> {
    const [result] = await eslint.lintText(code, { filePath: join(ROOT, PATH) });
    return result!.messages.some((m) => m.ruleId === "no-restricted-syntax" && m.message.startsWith(MESSAGE));
  }

  it("R711000 reports t() as a setter's or useState's argument, a branch of one, or an arrow's body, and leaves a closure that translates later alone", async () => {
    for (const code of [
      'setError(t("x"));',
      'useState(cond ? t("x") : null);',
      'useState(cond && t("x"));',
      'useState(cond || t("x"));',
      'useState(() => t("x"));',
      'setNotice(() => t("x"));',
    ]) {
      expect(await hits(code), code).toBe(true);
    }
    for (const code of ['setStatus({ say: () => t("x") });', 'setError("x");', 'setError(authMessageOf(cause));', 'const text = t("x");']) {
      expect(await hits(code), code).toBe(false);
    }
  });
});

describe("a spec's pictures go through a helper (#9027)", () => {
  async function hits(code: string, path: string): Promise<boolean> {
    const [result] = await eslint.lintText(code, { filePath: join(ROOT, path) });
    return result!.messages.some((m) => m.ruleId === "no-restricted-syntax" && m.message.startsWith("No direct screenshot in a spec"));
  }

  it("#9027 a spec's direct screenshot is reported, on cy or on an element, and the two helpers' calls are not", async () => {
    for (const path of ["e2e/cypress/e2e/zz-probe.cy.ts", "e2e/cypress/component/zz-probe.cy.tsx"]) {
      for (const code of ['cy.screenshot("x");', 'cy.get("a").screenshot("x", { overwrite: true });', 'cy.get("a").first().screenshot();']) {
        expect(await hits(code, path), `${path}: ${code}`).toBe(true);
      }
      for (const code of ['evidenceShot("x");', 'evidenceShot("x", undefined, "a");', 'screenshot("x");']) {
        expect(await hits(code, path), `${path}: ${code}`).toBe(false);
      }
    }
  });
});
