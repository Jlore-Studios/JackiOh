// @vitest-environment node
// bot/web-gate.mjs, the night bot's `web tests` gate (#8277): which tests a change runs, when the engine's module is
// built, and that no file of the client reruns every test because a Vitest config imports it.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { loadConfigFromFile } from "vite";
import { describe, expect, it } from "vitest";

import { files } from "../test/sourceFiles.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");
const SCRIPT = join(ROOT, "bot/web-gate.mjs");
const CI = readFileSync(join(ROOT, ".github/workflows/ci.yml"), "utf8");

type Gate = {
  LANGUAGE_WORDS: RegExp;
  LEFT_OUT: readonly string[];
  moduleStep: (changed: readonly string[], tests: number) => "build" | "compile" | "none";
  readersOf: (changed: readonly string[], tests: ReadonlyMap<string, string>, helpers: ReadonlyMap<string, string>) => string[];
};
const gate = (await import(/* @vite-ignore */ SCRIPT)) as Gate;

/** One language's two files (#10756). */
const SENTENCES = "apps/web/src/i18n/vi.json";
const CARD_WORDS = "crates/cards/languages/vi.json";

/** What the gate runs for a change to `files`, by the committed tree's module graph. */
const selected = (...files: string[]): string[] =>
  execFileSync("node", [SCRIPT, "--list", ...files], { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] })
    .split("\n")
    .filter((line) => line !== "");

describe("#8277 the web gate's module", () => {
  it("is built for tests to load, and for what builds it", () => {
    expect(gate.moduleStep(["apps/web/src/game/Board.tsx"], 12)).toBe("build");
    expect(gate.moduleStep(["crates/engine/src/layers.rs", "apps/web/src/wire/generated/CardView.ts"], 9)).toBe("build");
    for (const file of [
      "Cargo.toml",
      "Cargo.lock",
      "rust-toolchain.toml",
      ".cargo/config.toml",
      "scripts/build-wasm.sh",
      "crates/wasm/src/lib.rs",
      "crates/engine/Cargo.toml",
      "crates/cards/build.rs",
    ]) {
      expect(gate.moduleStep([file], 0), file).toBe("build");
    }
  });

  it("is only compiled for a crate's change that no test reads, and left alone for no crate", () => {
    expect(gate.moduleStep(["crates/engine/src/layers.rs", "spec/rulings/R0058.md"], 0)).toBe("compile");
    expect(gate.moduleStep(["crates/cards/catalog.json"], 0)).toBe("compile");
    expect(gate.moduleStep(["spec/rulings/R0058.md", "infra/cloudflare.json"], 0)).toBe("none");
  });
});

describe("#8277 the tests that read a changed file by its path", () => {
  const tests = new Map([
    ["apps/web/src/a.test.ts", 'readSheet("src/game/board.css")'],
    ["apps/web/src/b.test.ts", "// board.css holds the lanes"],
    ["apps/web/src/c.test.ts", "for (const name of readdirSync(SRC)) {}"],
    ["apps/web/src/d.test.tsx", 'await setLocale("zh-CN");'],
    ["apps/web/src/e.test.tsx", 'expect(screen.getByText("开始")).toBeVisible();'],
    ["apps/web/src/f.test.tsx", 'import { chineseBoard } from "./test/chineseBoard.ts";'],
    ["apps/web/src/g.test.ts", 'await loadLanguage("es", data);'],
    ["apps/web/src/h.test.tsx", 'render(<Board />); // in English, whatever a reader picks'],
    ["apps/web/src/net/promote-production.test.ts", "readdirSync(dir)"],
  ]);
  const helpers = new Map([
    ["apps/web/src/test/chineseBoard.ts", 'setLocale("zh-CN")'],
    ["apps/web/src/test/board.tsx", "render(<Board />)"],
  ]);
  const read = (...changed: string[]): string[] => gate.readersOf(changed, tests, helpers).map((file) => file.replace("apps/web/src/", ""));

  it("runs a test that names the file and each that walks the tree, not one whose comment cites it", () => {
    expect(read("apps/web/src/game/board.css")).toEqual(["a.test.ts", "c.test.ts"]);
    expect(read("crates/engine/src/layers.rs")).toEqual([]);
  });

  it("runs every test that can read a language for a change to any language's words, by itself or through a helper", () => {
    const readers = ["d.test.tsx", "e.test.tsx", "f.test.tsx", "g.test.ts"];
    expect(read("apps/web/src/i18n/zh-CN.json")).toEqual(["c.test.ts", ...readers]);
    expect(read(SENTENCES)).toEqual(["c.test.ts", ...readers]);
    expect(read(CARD_WORDS)).toEqual(readers);
  });
});

describe("#8277 what the gate runs for the committed tree", () => {
  it("leaves out only what CI's unit shards leave out", () => {
    const shards = /--project web --project edge --shard[^|]*/.exec(CI)?.[0] ?? "";
    for (const glob of gate.LEFT_OUT) expect(shards).toContain(`--exclude '${glob}'`);
  });

  it("follows the module graph past a change to a shared file, without running every test", () => {
    const tests = selected("apps/web/src/net/navigate.ts");
    expect(tests).toContain("apps/web/src/net/navigate.test.ts");
    expect(tests).toContain("apps/web/src/routes/match.test.tsx");
    expect(tests).toContain("apps/web/src/static-pages.test.ts");
    expect(tests).not.toContain("apps/web/src/game/actions.test.ts");
    expect(tests.filter((file) => /\/src\/(audio|fx)\//.test(file))).toEqual([]);
  }, 120_000);

  it("has one file of the client that loads the Chinese dictionary, and one the other languages' words, when a test switches the language", () => {
    const client = [...files(join(ROOT, "apps/web/src"), ".ts", { excludeTests: true }), ...files(join(ROOT, "apps/web/src"), ".tsx", { excludeTests: true })];
    const loads = (pattern: RegExp): string[] =>
      client.filter((file) => pattern.test(readFileSync(file, "utf8"))).map((file) => relative(ROOT, file));
    expect(loads(/(?:import\(|from )"[^"]*zh-CN\.json"/)).toEqual(["apps/web/src/i18n/i18n.ts"]);
    expect(loads(/glob<[^(]*\((?:\["\.\/\*\.json", "!\.\/zh-CN\.json"|"[^"]*\/languages\/\*\.json")/)).toEqual(["apps/web/src/i18n/languages.ts"]);
  });

  it("knows every language's two files", () => {
    const folders = ["apps/web/src/i18n", "crates/cards/languages"];
    for (const folder of folders) {
      const words = files(join(ROOT, folder), ".json").map((file) => relative(ROOT, file));
      expect(words.length, folder).toBeGreaterThan(5);
      for (const file of words) expect(file).toMatch(gate.LANGUAGE_WORDS);
    }
  });

  it.each([["apps/web/src/i18n/zh-CN.json"], [SENTENCES], [CARD_WORDS]])("runs the language tests and a Chinese screen's for %s, and no English one", (words) => {
    const tests = selected(words);
    for (const name of ["i18n/i18n.test.ts", "i18n/LanguageButton.test.tsx", "writing.test.ts", "shop/Shop.test.tsx"]) {
      expect(tests).toContain(`apps/web/src/${name}`);
    }
    expect(tests).not.toContain("apps/web/src/routes/account.test.tsx");
  }, 120_000);
});

describe("#8277 the files that rerun every test of `vitest --changed`", () => {
  it.each(["vitest.config.ts", "apps/web/vitest.config.ts"])("%s imports none of the client, nor the shards' times", async (config) => {
    const loaded = await loadConfigFromFile({ command: "serve", mode: "test" }, join(ROOT, config), ROOT);
    const read = (loaded?.dependencies ?? []).map((file) => relative(ROOT, resolve(ROOT, file)));
    expect(read).toContain(config === "vitest.config.ts" ? "apps/web/src/test/shardSequencer.ts" : "apps/web/aliases.ts");
    // A test's own plugin may change how every test runs; the client's files and the shards' times do not.
    const client = read.filter((file) => file.startsWith("apps/web/src/") && !file.startsWith("apps/web/src/test/"));
    expect(client).toEqual([]);
    expect(read).not.toContain("apps/web/src/test/shardWeights.ts");
  });
});
