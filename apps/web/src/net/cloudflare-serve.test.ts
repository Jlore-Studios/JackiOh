// How Cloudflare answers a path that is no file of the build: public/_redirects rewrites the app's
// screens, wrangler.jsonc's `run_worker_first` hands the server's paths and the folders kept a year
// (#9590) to the Worker, and everything else gets the 404.html the build writes, with a 404 status (`not_found_handling`). A rewrite targets a folder, never its
// `index.html`, which Cloudflare answers with a 307 that would drop the path, and a page the
// build writes (static-pages.ts) is rewritten to its own folder: a rule wins over a file, and its
// slashed path is the file itself. deploy-routes.test.ts holds the rules to the route table and to
// the Worker's paths. #3127, R3127000: the 404 page is the client itself (static-pages.ts `notFoundHtml`), so it
// loads the entry script; static-pages.test.ts holds its fallback and its hand.
// #9231, R9231000: a card's page has no rule: `serve` reads the files the build writes the way the asset
// worker's `auto-trailing-slash` html handling does (miniflare's `assets.worker.js`, at wrangler's pinned version).

import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import {
  ADDRESSED_PUBLIC_FILES,
  HEADERS_FILE,
  NOINDEX_FILE,
  NOT_FOUND_FILE,
  PUBLIC_PAGES,
  SIGNED_IN_FILE,
  notFoundHtml,
  readChinese,
  writeStaticPages,
} from "../../static-pages.ts";
import { almanacShelf } from "../game/deckbuilder/shelf.ts";
import { CHINESE_TWINS, SITE_ORIGIN, chinesePathOf, paths } from "./navigate.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const PUBLIC = join(HERE, "../../public");

/** `_redirects`' rules, each `[from, to, status]`. */
const rules = readFileSync(join(PUBLIC, "_redirects"), "utf8")
  .split("\n")
  .map((line) => line.trim())
  .filter((line) => line !== "" && !line.startsWith("#"))
  .map((line) => line.split(/\s+/u));

/** The pages the build writes as `<path>/index.html`, R9232000's Chinese twins included. */
const EMITTED = new Set([...PUBLIC_PAGES.map((page) => page.path), ...CHINESE_TWINS.map(chinesePathOf)]);

/** R9506000: where every other screen is rewritten: the home page's head with nothing to see. */
const SIGNED_IN_TARGET = `/${SIGNED_IN_FILE.replace(/index\.html$/u, "")}`;

/** R9229000: where a screen with nothing to index is rewritten, and those screens. */
const NOINDEX_TARGET = `/${NOINDEX_FILE.replace(/index\.html$/u, "")}`;
const NOTHING_TO_INDEX = new Set(
  [
    paths.replays,
    paths.resetPassword,
    paths.dungeonStats,
    paths.assault,
    paths.puzzlesRush,
    paths.puzzlesBattle,
    paths.jlards,
    paths.jlardsHowTo,
    paths.jlardsPractice,
    paths.battlegrounds,
    paths.battlegroundsHowTo,
    paths.battlegroundsLeaderboard,
    paths.battlegroundsStats,
    paths.battlegroundsPuzzles,
    paths.battlegroundsLobby(":id"),
    paths.battlegroundsGame(":id"),
  ].flatMap((path) => [path, `${path}/`]),
);

describe("public/_redirects", () => {
  it("rewrites (200), never to an `index.html`: a page the build writes to its own folder, a screen with nothing to index to the noindex page, any other to the signed-in page", () => {
    expect(rules.length).toBeGreaterThan(0);
    for (const [from = "", to, status, ...rest] of rules) {
      expect(rest, from).toEqual([]);
      expect(status, from).toBe("200");
      expect(to, from).not.toMatch(/index\.html$/u);
      if (EMITTED.has(from)) expect(to, from).toBe(`${from}/`);
      else if (NOTHING_TO_INDEX.has(from)) expect(to, from).toBe(NOINDEX_TARGET);
      else expect(to, from).toBe(SIGNED_IN_TARGET);
    }
  });

  it("R9229000 serves each public screen its own file with a 200, and no redirect", () => {
    const rows = new Set(rules.map(([from = "", to = "", status = ""]) => `${from} ${to} ${status}`));
    for (const path of [
      paths.play,
      paths.tutorial,
      paths.dungeon,
      paths.tower,
      paths.towerInfiniteAssault,
      paths.purchases,
      paths.puzzles,
      paths.puzzlesInfinite,
      paths.puzzlesDaily,
      paths.puzzlesHall,
      paths.puzzlesLeaderboards,
    ]) {
      expect(EMITTED.has(path), path).toBe(true);
      expect(rows.has(`${path} ${path}/ 200`), path).toBe(true);
      expect(rules.map(([from]) => from), `${path}/ is its own file`).not.toContain(`${path}/`);
    }
  });

  it("lists both spellings of every other screen, with and without the trailing slash; a page the build writes serves its slashed path itself", () => {
    const from = new Set(rules.map(([source]) => source));
    for (const source of from) {
      if (source === undefined) continue;
      const bare = source.endsWith("/") ? source.slice(0, -1) : source;
      if (EMITTED.has(bare)) {
        expect(from.has(`${bare}/`), `${bare}/ is its own file`).toBe(false);
      } else {
        expect(from.has(bare), bare).toBe(true);
        expect(from.has(`${bare}/`), `${bare}/`).toBe(true);
      }
    }
    for (const { path } of PUBLIC_PAGES) {
      if (path !== "/") expect(from.has(path), path).toBe(true);
    }
  });
});

describe("the build's 404.html", () => {
  it("R3127000 ships no public/404.html: the build writes the page not_found_handling 404-page serves", () => {
    expect(existsSync(join(PUBLIC, "404.html"))).toBe(false);
  });

  it("R3127000 is the client's page: its entry script, noindex and a link home", () => {
    const page = notFoundHtml(readFileSync(join(HERE, "../../index.html"), "utf8"), SITE_ORIGIN);
    expect(page).toContain('src="/src/main.tsx"');
    expect(page).toContain('href="/"');
    expect(page).toContain('<meta name="robots" content="noindex" />');
    expect(page).not.toContain('rel="canonical"');
  });
});

describe("what each address answers", () => {
  let site = "";

  beforeAll(() => {
    site = mkdtempSync(join(tmpdir(), "jackioh-serve-"));
    for (const file of [...ADDRESSED_PUBLIC_FILES, HEADERS_FILE]) {
      mkdirSync(dirname(join(site, file)), { recursive: true });
      copyFileSync(join(PUBLIC, file), join(site, file));
    }
    writeStaticPages({
      template: readFileSync(join(HERE, "../../index.html"), "utf8"),
      pages: PUBLIC_PAGES,
      cards: CATALOG,
      patches: [],
      outDir: site,
      origin: SITE_ORIGIN,
      chinese: readChinese(join(HERE, "../..")),
    });
  });
  afterAll(() => {
    if (site !== "") rmSync(site, { recursive: true, force: true });
  });

  const isFile = (path: string): boolean => existsSync(join(site, path)) && statSync(join(site, path)).isFile();

  /** What Cloudflare answers `pathname` with: a rule's target, else the file, `.html` or folder that serves it, else the 404. */
  function serve(pathname: string): { status: number; file?: string; redirect?: string } {
    const rule = rules.find(([from = ""]) => new RegExp(`^${from.replace(/:[a-z]+/gu, "[^/]+")}$`, "u").test(pathname));
    const asked = rule?.[1] ?? pathname;
    if (asked.endsWith("/")) {
      return isFile(`${asked}index.html`) ? { status: 200, file: `${asked}index.html` } : { status: 404, file: `/${NOT_FOUND_FILE}` };
    }
    if (isFile(asked)) return { status: 200, file: asked };
    if (isFile(`${asked}.html`)) return { status: 200, file: `${asked}.html` };
    if (isFile(`${asked}/index.html`)) return { status: 307, redirect: `${asked}/` };
    return { status: 404, file: `/${NOT_FOUND_FILE}` };
  }

  it("R9506000 serves each signed-in screen the page with no hero", () => {
    for (const path of ["/match/abc", paths.decks, paths.shop, paths.collection, "/lobby/ABCDEF"]) {
      for (const spelling of [path, `${path}/`]) {
        expect(serve(spelling), spelling).toEqual({ status: 200, file: `/${SIGNED_IN_FILE}` });
      }
    }
    expect(readFileSync(join(site, SIGNED_IN_FILE), "utf8")).not.toContain("landing-");
  });

  it("R9231000 /almanac/core-001 answers 200 with its own file and no redirect", () => {
    expect(serve("/almanac/core-001")).toEqual({ status: 200, file: "/almanac/core-001.html" });
    expect(readFileSync(join(site, "almanac/core-001.html"), "utf8")).toContain(`${SITE_ORIGIN}/almanac/core-001"`);
    // The list keeps its own folder, and `_redirects` spells no card.
    expect(serve("/almanac")).toEqual({ status: 200, file: "/almanac/index.html" });
    expect(rules.filter(([from = ""]) => from.startsWith(`${paths.almanac}/`))).toEqual([]);
  });

  it("R9231000 /almanac/no-such-card answers the 404 page with a 404", () => {
    expect(serve("/almanac/no-such-card")).toEqual({ status: 404, file: `/${NOT_FOUND_FILE}` });
    expect(isFile(NOT_FOUND_FILE)).toBe(true);
  });

  it("R9232000 /zh-cn, /zh-cn/practice and /zh-cn/almanac/core-001 answer 200 with their own files, /zh-cn/no-such-page 404", () => {
    expect(serve("/zh-cn")).toEqual({ status: 200, file: "/zh-cn/index.html" });
    expect(serve("/zh-cn/practice")).toEqual({ status: 200, file: "/zh-cn/practice/index.html" });
    expect(serve("/zh-cn/almanac")).toEqual({ status: 200, file: "/zh-cn/almanac/index.html" });
    expect(serve("/zh-cn/almanac/core-001")).toEqual({ status: 200, file: "/zh-cn/almanac/core-001.html" });
    expect(readFileSync(join(site, "zh-cn/almanac/core-001.html"), "utf8")).toContain(`${SITE_ORIGIN}/zh-cn/almanac/core-001"`);
    for (const twin of CHINESE_TWINS.map(chinesePathOf)) expect(serve(twin).status, twin).toBe(200);
    for (const missing of ["/zh-cn/no-such-page", "/zh-cn/decks", "/zh-cn/privacy", "/zh-cn/almanac/no-such-card", "/zh-CN/practice"]) {
      expect(serve(missing), missing).toEqual({ status: 404, file: `/${NOT_FOUND_FILE}` });
    }
  });

  it("R9231000 the build's file count stays under the ceiling", () => {
    const count = (dir: string): number => readdirSync(dir, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile()).length;
    // The ceiling is the one the deploys' check names (check-assets.mjs), read from what it prints.
    const empty = mkdtempSync(join(tmpdir(), "jackioh-empty-"));
    const said = spawnSync(process.execPath, [join(HERE, "../../scripts/check-assets.mjs"), empty], { encoding: "utf8" }).stdout;
    rmSync(empty, { recursive: true, force: true });
    const ceiling = Number(/fewer than (\d+) of them/u.exec(said)?.[1]);
    expect(ceiling).toBeGreaterThan(0);
    const cards = almanacShelf(CATALOG, "cards").length;
    expect(cards).toBeGreaterThan(1500);
    // public/ is copied into every build; the pages the build writes come on top, the scripts' chunks a few hundred more.
    expect(count(PUBLIC) + count(site)).toBeLessThan(ceiling);
  });
});
