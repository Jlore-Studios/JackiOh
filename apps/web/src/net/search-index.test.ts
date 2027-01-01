// #3485, #9229: what Google should index, held to the files that serve it. Every sitemap.xml URL is
// https:// and its own canonical (head.ts `canonicalUrlFor`), every sitemap page but `/` has a 200
// rewrite rule (`public/_redirects`, whose emitted-page shape cloudflare-serve.test.ts pins), and the
// account-gated screens (main.tsx's `Gated` screens with no public content) stay out of the sitemap
// and are disallowed in `public/robots.txt` on purpose: a signed-out crawler gets sent to /login in
// JS, which Search Console records as "Page with redirect". `/creator` is no route and falls through
// to the 404 page (no rule, no canonical, R3127000's noindex page). R9229000: a screen with nothing to
// index is served the build's `noindex` page. R9506000: no rule serves `/`'s HTML, and the screens
// robots.txt blocks are served the build's `signed-in` page.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { NOINDEX_FILE, PUBLIC_PAGES, SIGNED_IN_FILE, listedPages, sitemapXml } from "../../static-pages.ts";
import { canonicalUrlFor } from "./head.ts";
import { CHINESE_TWINS, chinesePathOf, hasChineseTwin, paths, plainPathOf } from "./navigate.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const PUBLIC = join(HERE, "../../public");

/** `_redirects`' rules, each `[from, to, status]`. */
const rules = readFileSync(join(PUBLIC, "_redirects"), "utf8")
  .split("\n")
  .map((line) => line.trim())
  .filter((line) => line !== "" && !line.startsWith("#"))
  .map((line) => line.split(/\s+/u));

/** `robots.txt`'s `Disallow:` values, in order. */
const disallows = readFileSync(join(PUBLIC, "robots.txt"), "utf8")
  .split("\n")
  .map((line) => line.trim())
  .filter((line) => line.startsWith("Disallow:"))
  .map((line) => line.slice("Disallow:".length).trim());

/** Every `Gated` screen of main.tsx with no public content: fixed paths, then id-addressed prefixes. */
const GATED_FIXED = [
  paths.activate,
  paths.invite,
  paths.decks,
  paths.account,
  paths.leaderboard,
  paths.collection,
  paths.shop,
  paths.together,
  paths.daily,
];
const GATED_PREFIXES = ["/match/", "/series/", "/watch/", "/duos/", "/lobby/", "/daily/"];

/** R9229000: the screens with nothing to index. */
const NOTHING_TO_INDEX = [
  paths.replays,
  paths.resetPassword,
  paths.dungeonStats,
  paths.assault,
  paths.puzzlesRush,
  paths.puzzlesBattle,
  // robots.txt names none of these: anyone may read it, and the mode may be closed (R9262000).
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
];

/** Robots prefix rules: a `Disallow` value blocks every path that starts with it. */
const disallowed = (path: string): boolean => disallows.some((line) => path.startsWith(line));

const locsOf = (sitemap: string): string[] =>
  [...sitemap.matchAll(/<loc>([^<]*)<\/loc>/gu)].map((match) => match[1] ?? "");

describe("the indexed pages (#3485)", () => {
  it("every sitemap URL is https and its own canonical (sitemap-https-and-own-canonical)", () => {
    const origin = "https://jackioh.com";
    const sitemap = sitemapXml(PUBLIC_PAGES, origin);
    const locs = locsOf(sitemap);
    const english = listedPages(PUBLIC_PAGES).filter((page) => page.path !== paths.login);
    const twins = english.filter((page) => hasChineseTwin(page.path)).map((page) => chinesePathOf(page.path));
    expect(locs).toEqual([...english.map((page) => page.path), ...twins].map((path) => `${origin}${path}`));
    for (const page of PUBLIC_PAGES) {
      expect(canonicalUrlFor(page.path, origin), page.path).toBe(`${origin}${page.path}`);
    }
    for (const loc of locs) expect(loc.startsWith("https://"), loc).toBe(true);
  });

  it("every sitemap page has a 200 rule (sitemap-pages-have-200-rules)", () => {
    const rows = new Set(rules.map(([from = "", to = "", status = ""]) => `${from} ${to} ${status}`));
    for (const { path } of PUBLIC_PAGES) {
      // `/` is served directly and needs no rule.
      if (path === paths.landing) continue;
      expect(rows.has(`${path} ${path}/ 200`), path).toBe(true);
    }
  });

  it("R9232000 holds the Chinese pages to the English ones' rules", () => {
    const origin = "https://jackioh.com";
    const chinese = locsOf(sitemapXml(PUBLIC_PAGES, origin)).filter((loc) => new URL(loc).pathname.startsWith("/zh-cn"));
    expect(chinese.length).toBeGreaterThan(0);
    const rows = new Set(rules.map(([from = "", to = "", status = ""]) => `${from} ${to} ${status}`));
    for (const loc of chinese) {
      const pathname = new URL(loc).pathname;
      expect(loc.startsWith("https://"), loc).toBe(true);
      expect(canonicalUrlFor(pathname, origin), loc).toBe(loc);
      expect(rows.has(`${pathname} ${pathname}/ 200`), pathname).toBe(true);
      expect(disallowed(pathname), `${pathname} is disallowed`).toBe(false);
      for (const fixed of GATED_FIXED) expect(plainPathOf(pathname), loc).not.toBe(fixed);
    }
    for (const twin of CHINESE_TWINS) {
      expect(PUBLIC_PAGES.map((page) => page.path), twin).toContain(twin);
      for (const fixed of GATED_FIXED) expect(twin, fixed).not.toBe(fixed);
    }
    expect(canonicalUrlFor("/zh-cn/decks", origin)).toBeNull();
  });

  it("no gated route is in the sitemap (gated-routes-not-in-sitemap)", () => {
    const locs = locsOf(sitemapXml(listedPages(PUBLIC_PAGES), "https://jackioh.com"));
    for (const fixed of GATED_FIXED) {
      expect(PUBLIC_PAGES.map((page) => page.path), fixed).not.toContain(fixed);
    }
    for (const loc of locs) {
      const pathname = new URL(loc).pathname;
      for (const fixed of GATED_FIXED) expect(pathname, `${loc} vs ${fixed}`).not.toBe(fixed);
      for (const prefix of GATED_PREFIXES) {
        expect(pathname.startsWith(prefix), `${loc} vs ${prefix}`).toBe(false);
      }
    }
  });

  it("every gated route is disallowed (gated-routes-disallowed)", () => {
    for (const fixed of GATED_FIXED) expect(disallowed(fixed), fixed).toBe(true);
    for (const prefix of GATED_PREFIXES) {
      expect(disallows, prefix).toContain(prefix);
    }
  });

  it("#7865 R7865000 lists /developers and /arena now the Bot API is live, and robots.txt allows both", () => {
    const locs = locsOf(sitemapXml(listedPages(PUBLIC_PAGES), "https://jackioh.com")).map((loc) => new URL(loc).pathname);
    for (const path of [paths.developers, paths.arena]) {
      expect(locs, path).toContain(path);
      expect(
        disallows.some((line) => path === line || path.startsWith(line)),
        `${path} is disallowed`,
      ).toBe(false);
    }
  });

  it("R9506000 serves /'s HTML only at /, and the signed-in page only where robots.txt blocks", () => {
    expect(rules.filter(([, to]) => to === "/")).toEqual([]);
    const target = `/${SIGNED_IN_FILE.replace(/index\.html$/u, "")}`;
    const sent = rules.filter(([, to]) => to === target).map(([from = ""]) => from);
    expect(sent.length).toBeGreaterThan(0);
    for (const from of sent) expect(disallowed(from), `${from} is served the home page's head and crawled`).toBe(true);
  });

  it("R9229000 sends each screen with nothing to index to the noindex page, and lets a crawler read it", () => {
    const target = `/${NOINDEX_FILE.replace(/index\.html$/u, "")}`;
    const rows = new Set(rules.map(([from = "", to = "", status = ""]) => `${from} ${to} ${status}`));
    for (const path of NOTHING_TO_INDEX) {
      for (const spelling of [path, `${path}/`]) {
        expect(rows.has(`${spelling} ${target} 200`), spelling).toBe(true);
        expect(disallowed(spelling), `${spelling} is blocked, so its noindex is never read`).toBe(false);
      }
      expect(PUBLIC_PAGES.map((page) => page.path), path).not.toContain(path);
    }
    const sent = rules.filter(([, to]) => to === target).map(([from = ""]) => from.replace(/\/$/u, ""));
    expect([...new Set(sent)].sort()).toEqual([...NOTHING_TO_INDEX].sort());
  });

  it("R9229000 allows /play, whose signed-out hub links the solo modes", () => {
    expect(disallowed(paths.play)).toBe(false);
    expect(locsOf(sitemapXml(PUBLIC_PAGES, "https://jackioh.com"))).toContain(`https://jackioh.com${paths.play}`);
  });

  it("/creator falls to the 404 page (creator-falls-to-404)", () => {
    const routed: string[] = Object.values(paths).flatMap((path) => (typeof path === "string" ? [path] : []));
    expect(routed).not.toContain("/creator");
    const from = new Set(rules.map(([source = ""]) => source));
    expect(from.has("/creator")).toBe(false);
    expect(from.has("/creator/")).toBe(false);
    expect(canonicalUrlFor("/creator")).toBeNull();
  });
});
