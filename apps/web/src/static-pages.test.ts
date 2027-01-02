// The build's static pages (`apps/web/static-pages.ts`) and the public files it rewrites; `writeStaticPages` runs
// on a temp directory, so no test needs a full build.

import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { createElement } from "react";

import { render } from "@testing-library/react";
import { CATALOG } from "@jackioh/cards";
import { DECK_SIZE, GLITCH_DEF_ID, HERO_HEALTH, MAX_MANA } from "@jackioh/engine/config";
import type { CardDefs } from "@jackioh/shared";
import { fillParams } from "@jackioh/shared";
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import {
  ADDRESSED_PUBLIC_FILES,
  CARD_DESCRIPTION_CHARS,
  CONNECT_SRC_PLACEHOLDER,
  HEADERS_FILE,
  NOINDEX_FILE,
  NOT_FOUND_FILE,
  NOT_FOUND_HAND,
  PAGE_TEXT,
  PUBLIC_PAGES,
  SIGNED_IN_FILE,
  listedPages,
  VERSION_FILE,
  connectSources,
  noindexHtml,
  notFoundHtml,
  readChinese,
  sitemapXml,
  staticPages,
  versionEntryOf,
  writeStaticPages,
  type ChineseSource,
} from "../static-pages.ts";
import DevelopersPage from "./bots/DevelopersPage.tsx";
import { CardFace } from "./cards/CardFace.tsx";
import { faceModel } from "./cards/model.ts";
import { DEFAULT_FILTER, DEFAULT_SORT, almanacPool } from "./game/deckbuilder/filters.ts";
import { ASSAULT_SET, almanacShelf, hasCardPage, referencesOf } from "./game/deckbuilder/shelf.ts";
import { ASSAULT_OPEN, setAssaultOpenForTests } from "./assault/config.ts";
import { inLanguage } from "./i18n/i18n.ts";
import { CHINESE_TWINS, SITE_ORIGIN, chinesePathOf, hasChineseTwin, originOf, paths, siteOrigin } from "./net/navigate.ts";
import { alternatesFor, canonicalUrlFor, cardTitle, documentTitleFor } from "./net/head.ts";
import { newestFirst } from "./patches/history.ts";
import { releaseArtAssets, releaseArtPath } from "./patches/releaseArt.ts";
import { NOTE_SECTIONS, RELEASES, playerTitle, releaseGroups } from "./patches/releases.ts";
import { FIXTURE_PATCHES, FIXTURE_SNAPSHOTS, M1, M2, TIERED_PATCHES, TIERED_SNAPSHOTS, V1, V2, V3, fixtureDef } from "./patches/fixtures.ts";
import type { Patch, Snapshot } from "./patches/source.ts";
import CopyrightRoute from "./routes/copyright.tsx";
import PrivacyRoute from "./routes/privacy.tsx";
import TermsRoute from "./routes/terms.tsx";
import { SHIPPED_SETS } from "./wire/catalog.ts";
import { BOT_API_LIVE } from "./wire/serverConfig.ts";
import { cssFiles, files } from "./test/sourceFiles.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const TEMPLATE = readFileSync(join(HERE, "../index.html"), "utf8");
const REAL_PATCHES = JSON.parse(
  readFileSync(join(HERE, "../../../crates/cards/patches/patches.json"), "utf8"),
) as Patch[];

const ADDED_PATCH: Patch = {
  version: "v6-fourth",
  date: "2026-04-05",
  title: "Added later",
  source: "Fixture commit 4",
  notes: "A patch added to the list alone.",
  changes: [],
};

const CHINESE = readChinese(join(HERE, ".."));

/** The real Chinese tables, and an entry made from the English for each card a fixture catalog makes up. */
function chineseFor(cards: CardDefs): ChineseSource {
  const madeUp = Object.fromEntries(
    Object.values(cards).map((def) => [def.id, { name: def.name, base: def.base.text, radiant: def.radiant.text }]),
  );
  return { ...CHINESE, cards: { ...madeUp, ...CHINESE.cards } };
}

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function publicFiles(): string {
  const outDir = mkdtempSync(join(tmpdir(), "jackioh-static-"));
  dirs.push(outDir);
  for (const file of [...ADDRESSED_PUBLIC_FILES, HEADERS_FILE]) {
    const target = join(outDir, file);
    mkdirSync(dirname(target), { recursive: true });
    copyFileSync(join(HERE, "../public", file), target);
  }
  return outDir;
}

/** Writes every page and public file into a new directory. */
function writeAll(
  cards: CardDefs,
  patches: readonly Patch[],
  origin: string = SITE_ORIGIN,
  {
    supabaseUrl,
    snapshot,
  }: { supabaseUrl?: string | undefined; snapshot?: (version: string) => Snapshot | null } = {},
): string {
  const outDir = publicFiles();
  writeStaticPages({
    template: TEMPLATE,
    pages: PUBLIC_PAGES,
    cards,
    patches,
    ...(snapshot === undefined ? {} : { snapshot }),
    outDir,
    origin,
    supabaseUrl,
    chinese: chineseFor(cards),
  });
  return outDir;
}

const envValue = (file: string, key: string): string | undefined =>
  new RegExp(`^${key}=(.*)$`, "mu").exec(readFileSync(join(HERE, "..", file), "utf8"))?.[1];

function read(outDir: string, path: string): { html: string; doc: Document } {
  const html = readFileSync(join(outDir, path, "index.html"), "utf8");
  return { html, doc: new DOMParser().parseFromString(html, "text/html") };
}

function build(
  cards: CardDefs,
  patches: readonly Patch[],
  origin: string = SITE_ORIGIN,
): (path: string) => { html: string; doc: Document } {
  const outDir = writeAll(cards, patches, origin);
  return (path) => read(outDir, path);
}

const norm = (t: string | null | undefined): string => (t ?? "").replace(/\s+/gu, " ").trim();

function fixtureCatalog(): CardDefs {
  const card = fixtureDef(V3, "classic-001");
  return {
    ...(FIXTURE_SNAPSHOTS[V3] ?? {}),
    "classic-777": { ...card, id: "classic-777", index: "777", name: "Card Added Later" },
    [GLITCH_DEF_ID]: { ...card, id: GLITCH_DEF_ID, index: "T", name: "Glitch" },
    // Boss is reserved and not in SHIPPED_SETS (R1420).
    "boss-001": { ...card, id: "boss-001", index: "1", name: "Unreleased Boss", set: "Boss" },
  };
}

type JsonLd = {
  "@type": string;
  url?: string;
  image?: string;
  inLanguage?: string[];
  genre?: string;
  offers?: { price: number };
  itemListElement?: { position: number; name: string; item: string }[];
};

/** Every structured data block of a page, parsed. */
const jsonLd = (doc: Document): JsonLd[] =>
  [...doc.querySelectorAll('script[type="application/ld+json"]')].map((script) => JSON.parse(script.textContent ?? "") as JsonLd);

const attr = (doc: Document, selector: string, name: string): string | null | undefined =>
  doc.head.querySelector(selector)?.getAttribute(name);

/** The real catalog's pages, written once in setup for the tests that only read them (each write takes
 * seconds on a loaded runner), and removed after them. */
let realPages: ((path: string) => { html: string; doc: Document }) | undefined;
let realDir: string | undefined;
beforeAll(() => {
  const outDir = writeAll(CATALOG, REAL_PATCHES);
  // Kept past `afterEach`, which removes each test's own directories.
  dirs.splice(dirs.indexOf(outDir), 1);
  realDir = outDir;
  realPages = (path) => read(outDir, path);
});
afterAll(() => {
  if (realDir !== undefined) rmSync(realDir, { recursive: true, force: true });
});

function real(): (path: string) => { html: string; doc: Document } {
  if (realPages === undefined) throw new Error("the real pages are written in setup");
  return realPages;
}

describe("the static pages", () => {
  it("give every public page its own title, canonical link, description and one heading", () => {
    const page = real();
    for (const { path, description } of PUBLIC_PAGES) {
      const { doc } = page(path);
      const canonical = canonicalUrlFor(path);
      expect(doc.querySelectorAll("title"), path).toHaveLength(1);
      expect(doc.title, path).toBe(documentTitleFor(path));
      expect(doc.querySelectorAll('link[rel="canonical"]'), path).toHaveLength(1);
      expect(attr(doc, 'link[rel="canonical"]', "href"), path).toBe(canonical);
      expect(attr(doc, 'meta[property="og:url"]', "content"), path).toBe(canonical);
      // R9229000: `/`'s title is for search engines alone, so a shared link reads the game's name.
      expect(attr(doc, 'meta[property="og:title"]', "content"), path).toBe(path === paths.landing ? "JackiOh" : documentTitleFor(path));
      expect(attr(doc, 'meta[name="description"]', "content"), path).toBe(description);
      expect(attr(doc, 'meta[property="og:description"]', "content"), path).toBe(description);
      expect(doc.querySelectorAll("h1"), path).toHaveLength(1);
      const links = [...doc.querySelectorAll("#root .static-body nav a")].map((a) => a.getAttribute("href"));
      expect(links, path).toEqual(listedPages(PUBLIC_PAGES).map((other) => other.path).filter((other) => other !== path));
    }
    const source = new DOMParser().parseFromString(TEMPLATE, "text/html");
    expect(PUBLIC_PAGES[0]?.description).toBe(attr(source, 'meta[name="description"]', "content"));
  });

  it("hide their static text from a visitor whose script runs, show it without script, and keep the landing hero", () => {
    const page = real();
    for (const { path } of PUBLIC_PAGES) {
      const { html, doc } = page(path);
      const head = html.slice(0, html.indexOf("</head>"));
      expect(head.split(".static-body{display:none}"), path).toHaveLength(2);
      expect(head.split("<noscript><style>.static-body{display:block}</style></noscript>"), path).toHaveLength(2);
      const classes = [...(doc.getElementById("root")?.children ?? [])].map((child) => child.className);
      expect(classes, path).toEqual(path === paths.landing ? ["menu-shell"] : ["static-body"]);
      // R9506000: `/`'s text sits in the frame's column, after the hero.
      if (path === paths.landing) {
        const column = [...(doc.querySelector("#root .menu-shell__main")?.children ?? [])].map((child) => child.className);
        expect(column, path).toEqual(["landing tavern", "static-body"]);
      }
    }
  });

  it.each([
    ["the real catalog", CATALOG],
    ["the fixture catalog", fixtureCatalog()],
  ])("R630 list on /almanac exactly the shelf the almanac opens on, in catalog order, both faces filled in (%s)", (_name, cards) => {
    const { doc } = build(cards, [])(paths.almanac);
    const ids = [...doc.querySelectorAll("article")].map((article) => article.id);
    expect(ids).toEqual(almanacShelf(cards, "cards"));
    expect([...ids].sort()).toEqual([...almanacPool({ version: "test", cards }, DEFAULT_FILTER, DEFAULT_SORT)].sort());
    for (const article of doc.querySelectorAll("article")) expect(article.textContent, article.id).not.toContain("{");
  });

  it("R8851002 leave the Infinite Assault's cards off /almanac", () => {
    const { doc } = build(CATALOG, [])(paths.almanac);
    const listed = [...doc.querySelectorAll("article")].map((article) => CATALOG[article.id]?.set);
    expect(listed).toContain("Core");
    expect(listed).not.toContain("Infinite Assault");
  });

  it("R674 R1420 put a card added to a shipped set on /almanac with no other edit, and never Glitch or an unshipped set's card", () => {
    const cards = fixtureCatalog();
    const { doc } = build(cards, [])(paths.almanac);
    const ids = [...doc.querySelectorAll("article")].map((article) => article.id);
    expect(ids).toContain("classic-777");
    expect(ids).not.toContain(GLITCH_DEF_ID);
    expect(ids).not.toContain("boss-001");
    const bolt = fixtureDef(V3, "core-002");
    const text = doc.getElementById("core-002")?.textContent ?? "";
    expect(text).toContain(fillParams(bolt, "base"));
    expect(text).toContain(fillParams(bolt, "radiant"));
    expect(text).toContain("(2) Cost, Embiggened (+2)");
  });

  it.each([
    ["the fixture history and a patch added to it", [...FIXTURE_PATCHES, ADDED_PATCH]],
    ["the real history", REAL_PATCHES],
  ])("R388 R724000 list every patch on /patch-notes by release line, newest first, with its player note (%s)", (_name, patches) => {
    const { doc } = build({}, patches)(paths.patchNotes);
    expect([...doc.querySelectorAll(".static-body section > h2")].map((h) => h.textContent)).toEqual(
      releaseGroups(patches, RELEASES).map(({ release }) => release.name),
    );
    expect([...doc.querySelectorAll(".static-body article h3")].map((h) => h.textContent)).toEqual(
      newestFirst(patches).map((patch) => `${patch.version} ${playerTitle(patch)}`),
    );
    const text = doc.body.textContent ?? "";
    for (const patch of patches) {
      expect(text, patch.version).toContain(patch.date);
      for (const { key } of NOTE_SECTIONS) {
        for (const line of patch.player?.[key] ?? []) expect(text, patch.version).toContain(line);
      }
      // The record's notes are never what players read (R724001).
      expect(text, patch.version).not.toContain(patch.notes);
    }
    for (const { release } of releaseGroups(patches, RELEASES)) {
      expect(text, release.id).toContain(release.summary);
      for (const line of release.technical) expect(text, release.id).toContain(line);
    }
  });

  it("R7864002 write /developers either way, but keep it out of the sitemap and the nav, and unindexed, until the Bot API is live", () => {
    const developers = PUBLIC_PAGES.find((page) => page.path === paths.developers);
    expect(developers?.listed).toBe(BOT_API_LIVE);
    for (const live of [false, true]) {
      const pages = PUBLIC_PAGES.map((page) => (page.path === paths.developers ? { ...page, listed: live } : page));
      const outDir = publicFiles();
      writeStaticPages({ template: TEMPLATE, pages, cards: {}, patches: [], outDir, origin: SITE_ORIGIN, chinese: CHINESE });
      const { doc } = read(outDir, paths.developers);
      expect(doc.querySelector('meta[name="robots"]')?.getAttribute("content") ?? null, `live ${String(live)}`).toBe(
        live ? null : "noindex",
      );
      expect(doc.querySelector("#root .static-body section h2")?.textContent).toBe("Quickstart");
      const sitemap = readFileSync(join(outDir, "sitemap.xml"), "utf8");
      expect(sitemap.includes(`${SITE_ORIGIN}${paths.developers}<`), `live ${String(live)}`).toBe(live);
      const nav = [...read(outDir, paths.almanac).doc.querySelectorAll("#root .static-body nav a")].map((a) => a.getAttribute("href"));
      expect(nav.includes(paths.developers), `live ${String(live)}`).toBe(live);
    }
  });

  it("R7865000 write /arena as a public page, listed in the sitemap and every page's nav while the Bot API is live", () => {
    const arena = PUBLIC_PAGES.find((page) => page.path === paths.arena);
    expect(arena?.listed).toBe(BOT_API_LIVE);
    const outDir = writeAll({}, []);
    const { doc } = read(outDir, paths.arena);
    expect(doc.querySelector('meta[name="robots"]')).toBeNull();
    expect(doc.querySelector("#root .static-body section h2")?.textContent).toBe("The leaderboard");
    expect(readFileSync(join(outDir, "sitemap.xml"), "utf8")).toContain(`<loc>${SITE_ORIGIN}${paths.arena}</loc>`);
    const nav = [...read(outDir, paths.terms).doc.querySelectorAll("#root .static-body nav a")].map((a) => a.getAttribute("href"));
    expect(nav).toEqual(expect.arrayContaining([paths.arena, paths.developers]));
  });

  it("write the sitemap from the page table and SITE_ORIGIN: addresses, and no date the build does not know", () => {
    const outDir = writeAll({}, []);
    const sitemap = readFileSync(join(outDir, "sitemap.xml"), "utf8");
    expect(sitemap).toBe(sitemapXml(PUBLIC_PAGES));
    const locs = [...sitemap.matchAll(/<loc>([^<]*)<\/loc>/gu)].map((match) => match[1]);
    const english = listedPages(PUBLIC_PAGES).filter((page) => page.path !== paths.login);
    // R9232000: each page with a Chinese twin lists the twin after them all.
    const twins = english.filter((page) => hasChineseTwin(page.path)).map((page) => chinesePathOf(page.path));
    expect(locs).toEqual([...english.map((page) => page.path), ...twins].map((path) => `${SITE_ORIGIN}${path}`));
    expect(sitemap).not.toMatch(/lastmod|changefreq|priority/u);
  });

  it("R4605000 writes version.json naming the entry script of index.html", () => {
    const outDir = writeAll({}, []);
    const version = JSON.parse(readFileSync(join(outDir, VERSION_FILE), "utf8")) as { entry: string };
    const template = new DOMParser().parseFromString(TEMPLATE, "text/html");
    expect(version.entry).toBe(template.querySelector('script[type="module"]')?.getAttribute("src"));
    expect(version.entry).toBe(versionEntryOf(TEMPLATE));
    expect(version.entry).toBe("/src/main.tsx");
    // Vite adds `crossorigin` (check-production-bundle.test.ts `ENTRY_TAG`).
    expect(versionEntryOf('<script type="module" crossorigin src="/assets/index-test.js"></script>')).toBe(
      "/assets/index-test.js",
    );
    expect(() => {
      versionEntryOf("<html><head></head><body></body></html>");
    }).toThrow(/has no entry script/u);
  });

  it("name the host each build is served from in every address and in its CSP: jackioh.com in production, staging.jackioh.com on staging", () => {
    const production = originOf(envValue(".env.production", "VITE_SITE_ORIGIN"));
    const staging = originOf(envValue(".env.staging", "VITE_SITE_ORIGIN"));
    expect(production).toBe("https://jackioh.com");
    expect(staging).toBe(SITE_ORIGIN);
    for (const [origin, file] of [
      [production, ".env.production"],
      [staging, ".env.staging"],
    ] as const) {
      const other = origin === production ? staging : production;
      const supabase = envValue(file, "VITE_SUPABASE_URL");
      const outDir = writeAll(CATALOG, REAL_PATCHES, origin, { supabaseUrl: supabase });
      for (const { path } of PUBLIC_PAGES) {
        const { html, doc } = read(outDir, path);
        expect(attr(doc, 'link[rel="canonical"]', "href"), `${origin} ${path}`).toBe(`${origin}${path}`);
        expect(attr(doc, 'meta[property="og:url"]', "content"), `${origin} ${path}`).toBe(`${origin}${path}`);
        expect(attr(doc, 'meta[property="og:image"]', "content"), `${origin} ${path}`).toBe(`${origin}/og.png`);
        for (const block of jsonLd(doc)) {
          if (block["@type"] !== "BreadcrumbList") expect(block.url, `${origin} ${path}`).toBe(`${origin}/`);
        }
        expect(html, `${origin} ${path} names no other host`).not.toContain(other);
      }
      const locs = [...readFileSync(join(outDir, "sitemap.xml"), "utf8").matchAll(/<loc>([^<]*)<\/loc>/gu)].map(
        (match) => match[1],
      );
      const english = [
        ...listedPages(PUBLIC_PAGES)
          .filter((page) => page.path !== paths.login)
          .map((page) => page.path),
        // R9231000: then every card's page.
        ...almanacShelf(CATALOG, "cards").map((id) => paths.almanacCard(id)),
      ];
      // R9232000: then each Chinese twin.
      const twins = english.filter(hasChineseTwin).map(chinesePathOf);
      expect(locs, `${origin} sitemap`).toEqual([...english, ...twins].map((path) => `${origin}${path}`));
      const card = readFileSync(join(outDir, "almanac/core-001.html"), "utf8");
      expect(card, `${origin} card page`).toContain(`<link rel="canonical" href="${origin}${paths.almanacCard("core-001")}" />`);
      expect(card, `${origin} card page names no other host`).not.toContain(other);
      const robots = readFileSync(join(outDir, "robots.txt"), "utf8");
      expect(robots, `${origin} robots.txt`).toContain(`Sitemap: ${origin}/sitemap.xml`);
      expect(robots, `${origin} robots.txt names no other host`).not.toContain(other);
      const security = readFileSync(join(outDir, ".well-known/security.txt"), "utf8");
      expect(security, `${origin} security.txt`).toContain(`Canonical: ${origin}/.well-known/security.txt`);
      expect(security, `${origin} security.txt names no other host`).not.toContain(other);
      const headers = readFileSync(join(outDir, HEADERS_FILE), "utf8");
      const connect = /connect-src ([^;]+);/u.exec(headers)?.[1];
      // R2983000: Google Identity Services' requests beside the Supabase host the build signs in through.
      expect(connect, `${origin} _headers`).toBe(
        `'self' ${supabase ?? ""} https://accounts.google.com/gsi/ wss://${new URL(origin).host}`,
      );
      expect(connect, `${origin} _headers`).toBe(connectSources(origin, supabase));
      expect(headers, `${origin} _headers names no other host`).not.toContain(`wss://${new URL(other).host}`);
      expect(headers, `${origin} _headers leaves no placeholder`).not.toMatch(/%[A-Z_]+%/u);
    }
  });

  it("refuse a _headers file the build cannot fill: one without the CSP's placeholder, or with one nothing fills", () => {
    const write = (headers: string): void => {
      const outDir = publicFiles();
      writeFileSync(join(outDir, HEADERS_FILE), headers);
      writeStaticPages({ template: TEMPLATE, pages: PUBLIC_PAGES, cards: {}, patches: [], outDir, origin: SITE_ORIGIN, chinese: CHINESE });
    };
    const source = readFileSync(join(HERE, "../public", HEADERS_FILE), "utf8");
    expect(source).toContain(CONNECT_SRC_PLACEHOLDER);
    expect(() => {
      write(source);
    }).not.toThrow();
    expect(() => {
      write(source.replace(CONNECT_SRC_PLACEHOLDER, "'self'"));
    }).toThrow(/does not spell %CONNECT_SRC%/u);
    expect(() => {
      write(`${source}/x\n  X-Other: %SOMETHING_ELSE%\n`);
    }).toThrow(/still holds %SOMETHING_ELSE%/u);
  });

  it("give the running app the bundle's own address for its canonical link, and the source files' when the build sets none", () => {
    expect(originOf(undefined)).toBe(SITE_ORIGIN);
    expect(originOf("")).toBe(SITE_ORIGIN);
    expect(originOf("https://jackioh.com/")).toBe("https://jackioh.com");
    expect(siteOrigin()).toBe(SITE_ORIGIN);
    try {
      vi.stubEnv("VITE_SITE_ORIGIN", "https://jackioh.com");
      expect(canonicalUrlFor(paths.privacy)).toBe("https://jackioh.com/privacy");
      expect(canonicalUrlFor("/nope")).toBeNull();
    } finally {
      vi.unstubAllEnvs();
    }
  });

  it("describe the game on the landing page without script: its lanes, mana, traps, numbers and sets", () => {
    const { doc } = real()(paths.landing);
    const text = doc.querySelector("#root .static-body")?.textContent ?? "";
    for (const want of [
      `${String(DECK_SIZE)}-card deck`,
      `${String(HERO_HEALTH)} Health`,
      `up to ${String(MAX_MANA)}`,
      "shared lanes",
      "face down in the backrow",
      "Radiant face",
      "tutorial",
      "play friends online",
      "almanac",
      "patch notes",
      ...SHIPPED_SETS,
    ]) {
      expect(text, want).toContain(want);
    }
  });

  it("R9230000 the static home page holds the description, both sections and the four links inside .static-body", () => {
    const body = real()(paths.landing).doc.querySelector("#root .static-body");
    if (body === null) throw new Error("the home page has static text");
    expect(norm(body.querySelector("p")?.textContent)).toContain("JackiOh is a 1v1 card game where you summon Units into lanes");
    expect([...body.querySelectorAll("section h2")].map((el) => norm(el.textContent))).toEqual(["How it plays", "Ways to play"]);
    for (const element of body.querySelectorAll("section")) expect(norm(element.querySelector("p")?.textContent)).not.toBe("");
    expect(
      [...body.querySelectorAll(":scope > p:last-of-type a")].map((el) => [norm(el.textContent), el.getAttribute("href")]),
    ).toEqual([
      ["Practice", "/practice"],
      ["Tutorial", "/tutorial"],
      ["Almanac", "/almanac"],
      ["Patch notes", "/patch-notes"],
    ]);
  });

  it("R9506000 the home page's static frame is the shell's, its rail empty", () => {
    const { doc } = real()(paths.landing);
    expect([...doc.querySelectorAll("#root > .menu-shell > *")].map((el) => [el.tagName, el.className])).toEqual([
      ["MAIN", "menu-shell__main"],
      ["DIV", "menu-shell__nav"],
    ]);
    const rail = doc.querySelector("#root .menu-shell__nav");
    expect(rail?.getAttribute("aria-hidden")).toBe("true");
    expect(rail?.childNodes).toHaveLength(0);
    expect(doc.querySelector("#root .landing-hero > header.landing-topbar")?.childNodes).toHaveLength(0);
    // No copy of the shell's icons, and no test id a spec could press before the client has started.
    expect(doc.querySelectorAll("#root svg, #root [data-testid]")).toHaveLength(0);
  });

  it("R9506000 the static home page still links Practice, out of sight", () => {
    const { doc } = real()(paths.landing);
    const links = [...doc.querySelectorAll(`#root a[href="${paths.practice}"]`)];
    expect(links.length).toBeGreaterThan(0);
    for (const link of links) expect(link.closest(".static-body"), link.outerHTML).not.toBeNull();
    expect(links.map((link) => norm(link.parentElement?.textContent))).toContain(
      "Play against the AI. No account needed. Pick a difficulty and play.",
    );
  });

  it("R9506000 the signed-in page has the home page's head and no hero", () => {
    const outDir = writeAll({}, []);
    expect(SIGNED_IN_FILE).toBe("signed-in/index.html");
    const doc = new DOMParser().parseFromString(readFileSync(join(outDir, SIGNED_IN_FILE), "utf8"), "text/html");
    const home = read(outDir, paths.landing).doc;
    /** The head's tags that name and preview the page. */
    const preview = (of: Document): string[] =>
      [...of.head.querySelectorAll('title, meta, link[rel="canonical"], link[rel="alternate"]')].map((el) => el.outerHTML);
    expect(preview(doc)).toEqual(preview(home));
    for (const selector of ['meta[property="og:title"]', 'meta[property="og:image"]', 'meta[name="twitter:card"]']) {
      expect(doc.head.querySelector(selector), selector).not.toBeNull();
    }
    expect(attr(doc, 'link[rel="canonical"]', "href")).toBe(`${SITE_ORIGIN}/`);
    expect(doc.querySelector('meta[name="robots"]')).toBeNull();
    expect(jsonLd(doc)).toEqual([]);
    expect(doc.querySelector('script[type="module"]')?.getAttribute("src")).toBe(versionEntryOf(TEMPLATE));
    expect(doc.head.innerHTML).toContain(".static-body{display:none}");
    expect([...(doc.getElementById("root")?.children ?? [])].map((child) => child.className)).toEqual(["static-body"]);
    expect(doc.querySelector(".landing")).toBeNull();
    expect(doc.querySelector("#root .static-body a")?.getAttribute("href")).toBe("/");
  });

  it("give every public page text of its own beyond its title and description", () => {
    const page = real();
    for (const { path, description } of PUBLIC_PAGES) {
      const { doc } = page(path);
      const body = doc.querySelector("#root .static-body");
      expect(body?.querySelector("p")?.textContent, path).toBe(description);
      if (path === paths.almanac || path === paths.patchNotes) continue;
      // #7864: /developers' text is `bots/developers.ts`', which its route draws too.
      if (path !== paths.developers) expect(PAGE_TEXT[path], path).toBeDefined();
      const sections = [...(body?.querySelectorAll("section") ?? [])];
      expect(sections.length, `${path} has a section`).toBeGreaterThan(0);
      for (const element of sections) {
        expect(element.querySelector("h2")?.textContent?.trim() ?? "", `${path} section heading`).not.toBe("");
        const texts = [...element.querySelectorAll("p, li")].map((el) => el.textContent?.trim() ?? "");
        expect(texts.length, `${path} section text`).toBeGreaterThan(0);
        for (const text of texts) expect(text, path).not.toBe("");
      }
    }
  });

  it("quote /privacy, /terms and /copyright word for word from their own pages", () => {
    const page = real();
    const cases = [
      [PrivacyRoute, paths.privacy],
      [TermsRoute, paths.terms],
      [CopyrightRoute, paths.copyright],
      [DevelopersPage, paths.developers],
    ] as const;
    for (const [Route, path] of cases) {
      const { unmount } = render(createElement(Route));
      const said = new Set(
        [...document.querySelectorAll("section h2, section h3, section p, section li")].map((el) => norm(el.textContent)),
      );
      unmount();
      const { doc } = page(path);
      const statics = [
        ...doc.querySelectorAll("#root .static-body section h2, #root .static-body section p, #root .static-body section li"),
      ];
      expect(statics.length, `${path} static-pages.ts PAGE_TEXT has text`).toBeGreaterThan(0);
      for (const el of statics) {
        expect(said, `${path} static-pages.ts PAGE_TEXT quotes its route: ${norm(el.textContent)}`).toContain(
          norm(el.textContent),
        );
      }
    }
  });

  it("R9591000 every page loads old-browser.js before the entry script", () => {
    const outDir = realDir ?? "";
    const pages = [
      ...PUBLIC_PAGES.map(({ path }) => join(path, "index.html")),
      "zh-cn/index.html",
      "almanac/core-001.html",
      NOINDEX_FILE,
      SIGNED_IN_FILE,
      NOT_FOUND_FILE,
    ];
    for (const path of pages) {
      const doc = new DOMParser().parseFromString(readFileSync(join(outDir, path), "utf8"), "text/html");
      const scripts = [...doc.querySelectorAll("script[src]")];
      expect(
        scripts.map((script) => script.getAttribute("src")),
        path,
      ).toEqual(["/old-browser.js", "/src/main.tsx"]);
      // A classic script that waits for nothing: it must be listening when the module fails. (The build moves the
      // module's tag into <head>, where it is still deferred, so it runs after this one all the same.)
      expect([...scripts[0]!.attributes].map((a) => a.name), path).toEqual(["src"]);
    }
  });
});

describe("R9229000 what each page tells a search engine", () => {
  const TITLE = "JackiOh: 1v1 card game in your browser";
  const PHRASE = "1v1 card game in your browser";
  /** The public screens #9229 gave a page, by name: not read from the table they are checked against. */
  const SCREENS = [
    "/play",
    "/tutorial",
    "/dungeon",
    "/tower",
    "/tower/infinite-assault",
    "/purchases",
    "/puzzles",
    "/puzzles/infinite",
    "/puzzles/daily",
    "/puzzles/hall-of-fame",
    "/puzzles/leaderboards",
  ];
  const parse = (html: string): Document => new DOMParser().parseFromString(html, "text/html");

  it("R9229000 titles / for search engines alone", () => {
    const { doc } = real()(paths.landing);
    expect(doc.title).toBe(TITLE);
    expect(documentTitleFor(paths.landing)).toBe(TITLE);
    expect(attr(doc, 'meta[property="og:title"]', "content")).toBe("JackiOh");
    expect(parse(TEMPLATE).title).toBe(TITLE);

    const others = PUBLIC_PAGES.filter((page) => page.path !== paths.landing).map((page) => real()(page.path).doc.title);
    others.push(parse(notFoundHtml(TEMPLATE, SITE_ORIGIN)).title, parse(noindexHtml(TEMPLATE, SITE_ORIGIN)).title);
    for (const title of others) expect(title).not.toContain(PHRASE);

    expect(parse(TEMPLATE).body.textContent).not.toContain(PHRASE);
    expect(readFileSync(join(HERE, "../public/manifest.webmanifest"), "utf8")).not.toContain(PHRASE);
    // No string the client draws holds it: only the tab title and its translation.
    const holders = [".ts", ".tsx", ".json"]
      .flatMap((ending) => files(HERE, ending, { excludeTests: true }))
      .filter((path) => readFileSync(path, "utf8").includes(PHRASE))
      .map((path) => relative(HERE, path).replaceAll("\\", "/"));
    // Every language's table holds the English sentence as its key (R9596000), so any of them may.
    expect(holders).toContain("i18n/zh-CN.json");
    expect(holders.filter((path) => !/^i18n\/[\w-]+\.json$/.test(path))).toEqual(["net/head.ts"]);
  });

  it("R9229000 writes a page for each public screen: its own title, description, canonical, one heading and text", () => {
    const seen = { title: new Set<string>(), description: new Set<string>(), text: new Set<string>() };
    for (const { path } of PUBLIC_PAGES) {
      if (SCREENS.includes(path)) continue;
      const { doc } = real()(path);
      seen.title.add(doc.title);
      seen.description.add(attr(doc, 'meta[name="description"]', "content") ?? "");
    }
    for (const path of SCREENS) {
      const { doc } = real()(path);
      const description = attr(doc, 'meta[name="description"]', "content") ?? "";
      const text = norm([...doc.querySelectorAll("#root .static-body section")].map((el) => el.textContent).join(" "));
      for (const [kind, value] of [["title", doc.title], ["description", description], ["text", text]] as const) {
        expect(value, `${path} ${kind}`).not.toBe("");
        expect(seen[kind].has(value), `${path} repeats another page's ${kind}`).toBe(false);
        seen[kind].add(value);
      }
      expect(attr(doc, 'link[rel="canonical"]', "href"), path).toBe(`${SITE_ORIGIN}${path}`);
      expect(doc.querySelectorAll("h1"), path).toHaveLength(1);
      expect(doc.querySelector('meta[name="robots"]'), path).toBeNull();
    }
  });

  it("R9229000 writes the noindex page: the client's entry, noindex, and no address of its own", () => {
    const html = readFileSync(join(writeAll({}, []), NOINDEX_FILE), "utf8");
    expect(NOINDEX_FILE).toBe("noindex/index.html");
    const doc = parse(html);
    expect(attr(doc, 'meta[name="robots"]', "content")).toBe("noindex");
    expect(doc.title).toBe("JackiOh");
    expect(doc.querySelector('script[type="module"]')?.getAttribute("src")).toBe(versionEntryOf(TEMPLATE));
    expect(doc.querySelector('link[rel="canonical"]')).toBeNull();
    expect(doc.querySelector('meta[property="og:url"]')).toBeNull();
    expect(jsonLd(doc)).toEqual([]);
    expect(doc.querySelectorAll("h1")).toHaveLength(1);
    expect(doc.querySelector("#root .static-body a")?.getAttribute("href")).toBe("/");
    expect(doc.querySelector(".landing")).toBeNull();
  });

  it("R9229000 parses every JSON-LD block: VideoGame and WebSite on / alone, and each breadcrumb names its page's canonical", () => {
    for (const { path } of PUBLIC_PAGES) {
      const { doc } = real()(path);
      const blocks = jsonLd(doc);
      if (path === paths.landing) {
        expect(blocks.map((block) => block["@type"])).toEqual(["VideoGame", "WebSite"]);
        const [game] = blocks;
        expect(game?.image).toBe(`${SITE_ORIGIN}/og.png`);
        expect(game?.inLanguage).toEqual(["en", "zh-CN", "es", "pt-BR", "id", "zh-TW", "ja", "ko", "th", "vi", "tr", "fr"]);
        expect(game?.genre).toBe("Card game");
        expect(game?.offers?.price).toBe(0);
        continue;
      }
      expect(blocks.map((block) => block["@type"]), path).toEqual(["BreadcrumbList"]);
      const crumbs = blocks[0]?.itemListElement ?? [];
      expect(crumbs.map((crumb) => [crumb.position, crumb.item]), path).toEqual([
        [1, `${SITE_ORIGIN}/`],
        [2, attr(doc, 'link[rel="canonical"]', "href")],
      ]);
      expect(crumbs[0]?.name, path).toBe("Home");
      expect(crumbs[1]?.name, path).toBe(doc.querySelector("h1")?.textContent);
    }
    expect(jsonLd(parse(notFoundHtml(TEMPLATE, SITE_ORIGIN)))).toEqual([]);
  });

  it("R9229000 leaves /login indexed and in the nav, and out of the sitemap", () => {
    const { doc } = real()(paths.login);
    expect(doc.querySelector('meta[name="robots"]')).toBeNull();
    const nav = [...real()(paths.terms).doc.querySelectorAll("#root .static-body nav a")].map((a) => a.getAttribute("href"));
    expect(nav).toContain(paths.login);
    expect(readFileSync(join(realDir ?? "", "sitemap.xml"), "utf8")).not.toContain(`${SITE_ORIGIN}${paths.login}<`);
  });

  it("R9229000 dates /patch-notes and /almanac by the newest patch, and no other screen", () => {
    const sitemap = readFileSync(join(realDir ?? "", "sitemap.xml"), "utf8");
    // R9231000: a card's page is dated on its own, by the patches that changed it.
    const dated = [...sitemap.matchAll(/<loc>([^<]*)<\/loc><lastmod>([^<]*)<\/lastmod>/gu)]
      .filter((match) => !/\/almanac\/[^/]+$/u.test(match[1] ?? ""))
      .map((match) => [match[1], match[2]]);
    const newest = REAL_PATCHES.map((patch) => patch.date).sort().at(-1);
    expect(dated).toEqual([
      [`${SITE_ORIGIN}${paths.patchNotes}`, newest],
      [`${SITE_ORIGIN}${paths.almanac}`, newest],
      [`${SITE_ORIGIN}${chinesePathOf(paths.almanac)}`, newest],
    ]);
  });
});

describe("R9231000 each card's own page", () => {
  const SHELF = almanacShelf(CATALOG, "cards");
  const cardOf = (id: string) => {
    const def = CATALOG[id];
    if (def === undefined) throw new Error(`the catalog has no ${id}`);
    return def;
  };
  const cardHtml = (id: string): string => readFileSync(join(realDir ?? "", `almanac/${id}.html`), "utf8");
  const cardDoc = (id: string): Document => new DOMParser().parseFromString(cardHtml(id), "text/html");

  it("R9231000 writes one page per card of the shelf, each with its own title, canonical, heading, base and Radiant text", () => {
    const written = readdirSync(join(realDir ?? "", "almanac")).filter((name) => name !== "index.html");
    expect(written.sort()).toEqual(SHELF.map((id) => `${id}.html`).sort());
    expect(SHELF.length).toBeGreaterThan(1500);
    const titles = new Set<string>();
    const canonicals = new Set<string>();
    // Read as text: a DOM for each of ~1,500 pages would take the test seconds.
    for (const id of SHELF) {
      const html = cardHtml(id);
      const title = /<title>([^<]*)<\/title>/u.exec(html)?.[1] ?? "";
      const canonical = /<link rel="canonical" href="([^"]*)"/u.exec(html)?.[1] ?? "";
      titles.add(title);
      canonicals.add(canonical);
      expect(canonical, id).toBe(`${SITE_ORIGIN}${paths.almanacCard(id)}`);
      expect(html.match(/<link rel="canonical"/gu), id).toHaveLength(1);
      expect(html.match(/<h1>/gu), id).toHaveLength(1);
      expect(html, id).not.toContain("\uE000");
      // No inline art: a page stays small.
      expect(html.length, id).toBeLessThan(TEMPLATE.length + 4_000);
    }
    expect(titles.size).toBe(SHELF.length);
    expect(canonicals.size).toBe(SHELF.length);

    const sample = ["core-001", "core-002", "core-t-rush"].map((id) => [id, cardOf(id)] as const);
    for (const [id, def] of sample) {
      const doc = cardDoc(id);
      const url = `${SITE_ORIGIN}${paths.almanacCard(id)}`;
      expect(doc.title, id).toBe(`${def.name} · JackiOh card`);
      expect(doc.title, id).toBe(cardTitle(def.name));
      expect(doc.querySelector("h1")?.textContent, id).toBe(def.name);
      expect(attr(doc, 'meta[property="og:title"]', "content"), id).toBe(doc.title);
      expect(attr(doc, 'meta[property="og:url"]', "content"), id).toBe(url);
      const description = attr(doc, 'meta[name="description"]', "content") ?? "";
      expect(description, id).toContain(def.name);
      expect(attr(doc, 'meta[property="og:description"]', "content"), id).toBe(description);
      expect(Array.from(description).length, id).toBeLessThanOrEqual(CARD_DESCRIPTION_CHARS + 1);
      const body = norm(doc.querySelector("#root .static-body")?.textContent);
      expect(body, id).toContain(norm(fillParams(def, "base")));
      expect(body, id).toContain(norm(fillParams(def, "radiant")));
      for (const fact of [def.set, def.type, def.rarity]) expect(body, id).toContain(fact);
      expect(doc.querySelector('meta[name="robots"]'), id).toBeNull();
      expect(doc.querySelector('script[type="module"]')?.getAttribute("src"), id).toBe(versionEntryOf(TEMPLATE));
      expect([...doc.querySelectorAll("#root .static-body a")].map((a) => a.getAttribute("href")), id).toContain(paths.almanac);
      const blocks = jsonLd(doc);
      expect(blocks.map((block) => block["@type"]), id).toEqual(["BreadcrumbList"]);
      expect(blocks[0]?.itemListElement?.map((crumb) => [crumb.position, crumb.name, crumb.item]), id).toEqual([
        [1, "Home", `${SITE_ORIGIN}/`],
        [2, "Almanac", `${SITE_ORIGIN}${paths.almanac}`],
        [3, def.name, url],
      ]);
    }
    const unit = cardOf("core-001");
    const facts = norm(cardDoc("core-001").querySelector("#root .static-body p")?.textContent);
    expect(facts).toContain(`${String(unit.base.attack)} Attack`);
    expect(facts).toContain(`${String(unit.base.health)} Health`);
    for (const tag of unit.tags) expect(facts).toContain(tag);

    // Each card and token its text names is a link to that card's page, and only one with a page is linked.
    for (const id of SHELF) {
      const def = cardOf(id);
      const named = referencesOf(CATALOG, def);
      const linked = [...cardHtml(id).matchAll(/<a href="\/almanac\/([^"]+)"/gu)].map((match) => match[1]);
      expect(linked, id).toEqual(named.filter(hasCardPage).map((card) => card.id));
    }
    expect(SHELF.some((id) => referencesOf(CATALOG, cardOf(id)).some(hasCardPage))).toBe(true);
  });

  it("R10929000 a card's page names its class", () => {
    const facts = (id: string): string => norm(cardDoc(id).querySelector("#root .static-body p")?.textContent);
    expect(facts("core-001")).toContain(" · Class: Warlord · ");
    expect(facts("core-002")).toContain(" · Class: Neutral · ");
    expect(facts("core-t-rush")).not.toContain("Class");
  });

  it("R9231000 writes no page for Glitch or an Infinite Assault card", () => {
    const hidden = Object.keys(CATALOG).filter((id) => id === GLITCH_DEF_ID || cardOf(id).set === ASSAULT_SET);
    expect(hidden.length).toBeGreaterThan(1);
    for (const id of hidden) {
      expect(existsSync(join(realDir ?? "", `almanac/${id}.html`)), id).toBe(false);
    }
  });

  it("R9231000 escapes names outside ASCII and HTML's own characters", () => {
    for (const name of ["Spiritually 中国", '"Miss" Mrow', "Forever&"]) {
      const id = SHELF.find((candidate) => cardOf(candidate).name === name);
      if (id === undefined) throw new Error(`the catalog has no card named ${name}`);
      const html = cardHtml(id);
      const doc = cardDoc(id);
      expect(doc.title, name).toBe(cardTitle(name));
      expect(doc.querySelector("h1")?.textContent, name).toBe(name);
      expect(attr(doc, 'meta[property="og:title"]', "content"), name).toBe(cardTitle(name));
      expect(attr(doc, 'meta[name="description"]', "content"), name).toContain(name);
      expect(jsonLd(doc)[0]?.itemListElement?.at(-1)?.name, name).toBe(name);
      if (name.includes('"')) expect(html).toContain("<h1>&#34;Miss&#34; Mrow</h1>");
      if (name.includes("&")) expect(html).toContain("<h1>Forever&#38;</h1>");
    }
    // A name that would close the structured data's script stays inside it.
    const cards: CardDefs = { "core-001": { ...cardOf("core-001"), name: "</script><b>" } };
    const outDir = writeAll(cards, []);
    const doc = new DOMParser().parseFromString(readFileSync(join(outDir, "almanac/core-001.html"), "utf8"), "text/html");
    expect(doc.querySelector("h1")?.textContent).toBe("</script><b>");
    expect(jsonLd(doc)[0]?.itemListElement?.at(-1)?.name).toBe("</script><b>");
    expect(doc.querySelector("#root b")).toBeNull();
  });

  it("R9231000 lists every card's page in the sitemap, dated by the newest patch that changed it", () => {
    const sitemap = readFileSync(join(realDir ?? "", "sitemap.xml"), "utf8");
    const entries = new Map(
      [...sitemap.matchAll(/<url><loc>([^<]*)<\/loc>(?:<lastmod>([^<]*)<\/lastmod>)?<\/url>/gu)].map((match) => [match[1], match[2]]),
    );
    for (const id of SHELF) {
      const newest = REAL_PATCHES.filter((patch) => patch.changes.some((change) => change.id === id)).at(-1)?.date;
      const url = `${SITE_ORIGIN}${paths.almanacCard(id)}`;
      expect(entries.has(url), id).toBe(true);
      expect(entries.get(url), id).toBe(newest);
    }

    const patch = (version: string, date: string, id: string): Patch => ({
      ...ADDED_PATCH,
      version,
      date,
      changes: [{ id, name: id, kind: "changed" }],
    });
    const cards: CardDefs = { "core-001": cardOf("core-001"), "core-002": cardOf("core-002") };
    const outDir = writeAll(cards, [patch("v1", "2026-01-01", "core-001"), patch("v2", "2026-02-02", "core-001")]);
    const dated = readFileSync(join(outDir, "sitemap.xml"), "utf8");
    expect(dated).toContain(`<loc>${SITE_ORIGIN}${paths.almanacCard("core-001")}</loc><lastmod>2026-02-02</lastmod>`);
    expect(dated).toContain(`<loc>${SITE_ORIGIN}${paths.almanacCard("core-002")}</loc></url>`);
  });

  it("R9231000 links each card's page from /almanac", () => {
    const { doc } = real()(paths.almanac);
    for (const article of doc.querySelectorAll("article")) {
      expect(article.querySelector("h2 a")?.getAttribute("href"), article.id).toBe(paths.almanacCard(article.id));
    }
    expect(doc.querySelectorAll("article h2 a")).toHaveLength(SHELF.length);
  });
});

describe("#2681 the release artwork beside the static pages", () => {
  const snapshot = (version: string): Snapshot | null => TIERED_SNAPSHOTS[version] ?? null;
  // V1 is a major, V2 and V3 patches and M1 and M2 micros (R3012001).
  const patches = TIERED_PATCHES;

  it("R3012001 writes release art for every major and patch, a still companion for each major, and no file for a new micro", () => {
    const outDir = writeAll(fixtureCatalog(), patches, SITE_ORIGIN, { snapshot });
    expect(readdirSync(join(outDir, "release-art")).sort()).toEqual([`${V1}-still.svg`, `${V1}.svg`, `${V2}.svg`, `${V3}.svg`].sort());
    expect(existsSync(join(outDir, releaseArtPath(M1)))).toBe(false);
    expect(existsSync(join(outDir, releaseArtPath(M2)))).toBe(false);
    // Nothing in any file moves; a major's `-still` file is its poster.
    const assets = releaseArtAssets(patches, snapshot);
    expect(assets).toHaveLength(4);
    for (const asset of assets) {
      const written = readFileSync(join(outDir, asset.path), "utf8");
      expect(written, asset.path).toBe(asset.svg);
      expect(written, asset.path).not.toMatch(/<style|<animate|@keyframes|animation/u);
    }
    expect(readFileSync(join(outDir, releaseArtPath(V1, "still")), "utf8")).toBe(readFileSync(join(outDir, releaseArtPath(V1)), "utf8"));
    expect(existsSync(join(outDir, "patch-notes", "index.html"))).toBe(true);
    expect(existsSync(join(writeAll(fixtureCatalog(), patches), "release-art"))).toBe(false);
  });

  it("#2681 the dev server draws a release's artwork when asked, and passes every other path on", () => {
    type Handler = (request: { url?: string }, response: { setHeader: (name: string, value: string) => void; end: (body: string) => void }, next: (error?: unknown) => void) => void;
    const plugin = staticPages() as unknown as {
      configResolved: (config: unknown) => void;
      configureServer: (server: { middlewares: { use: (handler: Handler) => void } }) => void;
    };
    plugin.configResolved({ root: join(HERE, ".."), build: { outDir: "dist" }, env: {} });
    let handler: Handler | null = null;
    plugin.configureServer({ middlewares: { use: (use) => (handler = use) } });
    const serve = (url: string): { body: string | null; type: string | null; passed: boolean } => {
      const seen = { body: null as string | null, type: null as string | null, passed: false };
      handler?.(
        { url },
        {
          setHeader: (name, value) => {
            if (name === "Content-Type") seen.type = value;
          },
          end: (body) => {
            seen.body = body;
          },
        },
        () => {
          seen.passed = true;
        },
      );
      return seen;
    };
    // The real history, with a query string.
    const poster = serve(`${releaseArtPath("v0.4.0")}?t=1`);
    expect(poster.type).toBe("image/svg+xml");
    expect(poster.body).toContain("v0.4.0");
    expect(poster.body).not.toContain("<style");
    expect(serve(releaseArtPath("v0.4.0", "still")).body).toBe(poster.body);
    expect(serve(releaseArtPath("v0.4.1")).body).toContain("v0.4.1");
    expect(serve(releaseArtPath("v0.1.0b")).body).toContain("v0.1.0b");
    for (const url of [releaseArtPath("v0.4.1", "still"), "/release-art/nobody.svg", "/patch-notes", "/", "/release-art/"]) {
      const seen = serve(url);
      expect(seen.passed, url).toBe(true);
      expect(seen.body, url).toBeNull();
    }
  });
});

describe("R3127000 the 404 page", () => {
  function page(): { html: string; doc: Document } {
    const html = readFileSync(join(writeAll({}, []), NOT_FOUND_FILE), "utf8");
    return { html, doc: new DOMParser().parseFromString(html, "text/html") };
  }

  type Shape = { tag: string; attrs: string[]; style: string; text: string; children: Shape[] };
  const shapeOf = (el: Element): Shape => ({
    tag: el.tagName.toLowerCase(),
    attrs: [...el.attributes]
      .filter((a) => a.name !== "style")
      .map((a) => `${a.name}=${a.value}`)
      .sort(),
    style: (el as HTMLElement).style.cssText,
    text: [...el.childNodes]
      .filter((node) => node.nodeType === Node.TEXT_NODE)
      .map((node) => node.textContent ?? "")
      .join(""),
    children: [...el.children].map(shapeOf),
  });

  it("R3127000 writes 404.html from the built index.html: its entry script, noindex, the 404 title, no canonical", () => {
    const outDir = writeAll({}, []);
    const { html, doc } = page();
    const entry = (source: Document): string | null | undefined =>
      source.querySelector('script[type="module"]')?.getAttribute("src");
    const template = new DOMParser().parseFromString(TEMPLATE, "text/html");
    expect(entry(doc)).toBe("/src/main.tsx");
    expect(entry(doc)).toBe(entry(template));
    expect(attr(doc, 'meta[name="robots"]', "content")).toBe("noindex");
    expect(doc.title).toBe(documentTitleFor(`/${NOT_FOUND_FILE}`));
    expect(doc.title).toBe("Page not found · JackiOh");
    expect(attr(doc, 'meta[property="og:title"]', "content")).toBe(doc.title);
    expect(doc.querySelector('link[rel="canonical"]')).toBeNull();
    expect(doc.querySelector('meta[property="og:url"]')).toBeNull();
    expect(doc.querySelector('script[type="application/ld+json"]')).toBeNull();
    // The shared shell is kept: the viewport, the fonts' preloads, the client's root.
    expect(doc.querySelectorAll("#root")).toHaveLength(1);
    expect(doc.querySelectorAll('link[rel="preload"][as="font"]')).toHaveLength(2);
    for (const { path } of PUBLIC_PAGES) expect(existsSync(join(outDir, path, "index.html")), path).toBe(true);
    expect(html).toContain(`${SITE_ORIGIN}/og.png`);
    const other = "https://example.test";
    expect(notFoundHtml(TEMPLATE, other)).not.toContain(SITE_ORIGIN);
    expect(notFoundHtml(TEMPLATE, other)).toContain(`${other}/og.png`);
  });

  it("#4222 static-pages.ts installs the scene tables its faces draw through", () => {
    // Without this install `writeBundle` throws instead of writing 404.html; this pins it in place.
    const source = readFileSync(join(HERE, "../static-pages.ts"), "utf8");
    expect(source).toContain("installSceneData(SCENE_TABLES);");
    expect(source).toMatch(/from ["']\.\/src\/cards\/art\/sceneData\.ts["']/u);
  });

  it("R3127000 the hand is three placeholder Spell faces named Error, Not, Found with cost gems 4, 0, 4", () => {
    const faces = [...page().doc.querySelectorAll("#root .cf")];
    expect(faces).toHaveLength(3);
    expect(faces.map((face) => face.querySelector(".card-name")?.textContent)).toEqual(["Error", "Not", "Found"]);
    expect(faces.map((face) => face.querySelector(".cost-gem")?.textContent)).toEqual(["4", "0", "4"]);
    expect(faces.map((face) => face.querySelector(".cost-gem")?.getAttribute("data-cost"))).toEqual(["4", "0", "4"]);
    expect(NOT_FOUND_HAND.map(({ name, cost }) => [name, cost])).toEqual([["Error", 4], ["Not", 0], ["Found", 4]]);
    for (const face of faces) {
      // A Spell with no attack or health, no rarity, set or crest: the gem's number is the only number on it.
      expect(face.getAttribute("data-card-type")).toBe("Spell");
      expect(face.getAttribute("data-foil")).toBe("none");
      expect(face.hasAttribute("data-rarity")).toBe(false);
      for (const part of [".cf-stats", ".cf-atk", ".cf-hp", ".cf-set", ".cf-gem", ".cf-crest", ".cf-watermark"]) {
        expect(face.querySelector(part), part).toBeNull();
      }
      expect(face.querySelector(".card-text")?.textContent).toBe("");
      expect(face.querySelector('.cf-art[data-art="procedural"]')).not.toBeNull();
      expect(face.textContent).toMatch(/^\d[A-Za-z]+Spell$/u);
    }
    for (const { id } of NOT_FOUND_HAND) expect(CATALOG[id], id).toBeUndefined();
  });

  it("R3127000 each hand card is what CardFace renders", () => {
    const faces = [...page().doc.querySelectorAll("#root .cf")];
    expect(faces).toHaveLength(NOT_FOUND_HAND.length);
    NOT_FOUND_HAND.forEach((card, i) => {
      const { container, unmount } = render(
        createElement(CardFace, {
          face: faceModel({ defId: card.id, name: card.name, type: "Spell", radiant: false, liveCost: card.cost }),
        }),
      );
      const rendered = container.firstElementChild;
      expect(rendered, card.name).not.toBeNull();
      expect(shapeOf(faces[i] as Element), card.name).toEqual(shapeOf(rendered as Element));
      unmount();
    });
  });

  it("R3127000 the fallback is the app's own look: the tavern board, the stacked logo, the fonts and the button home", () => {
    const { doc } = page();
    const root = doc.querySelector("#root");
    expect(root?.children).toHaveLength(1);
    const shell = root?.firstElementChild;
    expect(shell?.matches('div.app-shell.tavern.shell-panel[data-shown="true"]')).toBe(true);
    expect(shell?.getAttribute("data-testid")).toBe("not-found-static");
    const logo = shell?.querySelector("h1.shell-panel__brand > img.shell-panel__logo");
    expect(logo?.getAttribute("src")).toBe("/brand/jackioh-logo-stacked.svg");
    expect(logo?.getAttribute("alt")).toBe("JackiOh");
    expect(shell?.querySelector("section.panel.panel--auth")).not.toBeNull();
    const home = shell?.querySelector('a.button-secondary[href="/"]');
    expect(home?.textContent).toBe("Back to the start");
    // The logo's file and size are the client's own (shell/Loading.tsx SHELL_LOGO).
    const loading = readFileSync(join(HERE, "shell", "Loading.tsx"), "utf8");
    const shellLogo = /const SHELL_LOGO = \{ src: "([^"]+)", width: (\d+), height: (\d+) \}/u.exec(loading);
    expect([logo?.getAttribute("src"), logo?.getAttribute("width"), logo?.getAttribute("height")]).toEqual(shellLogo?.slice(1));
    const fonts = readFileSync(join(HERE, "fonts.css"), "utf8");
    const preloads = [...doc.querySelectorAll('link[rel="preload"][as="font"]')].map((link) => link.getAttribute("href") ?? "");
    expect(preloads).toHaveLength(2);
    for (const href of preloads) {
      expect(href.startsWith("/fonts/"), href).toBe(true);
      expect(fonts, href).toContain(href);
    }
    const tavern = readFileSync(join(HERE, "auth/tavern.css"), "utf8");
    expect(tavern).toContain('.tavern.shell-panel[data-shown="true"]');
    expect(tavern).toContain(".panel--auth::before");
    // Everything the fallback loads is the site's own (the CSP allows 'self' and data: images).
    for (const el of root?.querySelectorAll("[src], [href]") ?? []) {
      const url = el.getAttribute("src") ?? el.getAttribute("href") ?? "";
      expect(/^(\/(?!\/)|data:)/u.test(url), url).toBe(true);
    }
    const csp = readFileSync(join(HERE, "../public/_headers"), "utf8");
    expect(csp).toContain("img-src 'self' data:");
    expect(csp).toContain("font-src 'self'");
    expect(csp).toContain("style-src 'self' 'unsafe-inline'");
  });

  it("R3127000 the fallback shows with script off and while the entry script has not loaded: nothing hides it", () => {
    const { html, doc } = page();
    expect(html).not.toContain("static-body");
    expect(html).not.toContain("display:none");
    expect(html).not.toMatch(/<noscript/iu);
    expect(doc.querySelectorAll("style")).toHaveLength(0);
    expect(doc.querySelector("#root")?.children).toHaveLength(1);
    expect(doc.querySelector(".landing")).toBeNull();
    expect(new DOMParser().parseFromString(TEMPLATE, "text/html").querySelector("#root .landing")).not.toBeNull();
  });

  it("R3127000 the hand deals, fans, turns over and floats, and lies still and face up under Reduce motion", () => {
    const css = readFileSync(join(HERE, "notfound/hand.css"), "utf8");
    const block = (selector: string): string => {
      const start = css.indexOf(`${selector} {`);
      expect(start, selector).toBeGreaterThanOrEqual(0);
      return css.slice(start, css.indexOf("}", start));
    };
    // The card rests face up, and the slots rest fanned: every animation only runs toward them.
    expect(block(".nf-hand__card")).toContain("transform: rotateY(180deg);");
    expect(block(".nf-hand__slot")).toContain("transform: rotate(var(--turn));");
    for (const name of ["nf-hand-deal", "nf-hand-fan", "nf-hand-flip"]) {
      const frames = block(`@keyframes ${name}`);
      expect(frames, name).toContain("from {");
      // No keyframe that rests (`to` or `00%`) outside the float (#4009).
      expect(frames, name).not.toMatch(/\bto \{/u);
      expect(
        frames
          .split("\n")
          .some((line) => /^\s*\d+% \{/u.test(line)),
        name,
      ).toBe(false);
    }
    expect(css).toContain("@keyframes nf-hand-float");
    expect(css).toMatch(/\.nf-hand__slot:nth-child\(1\) \{ --turn: -15deg;/u);
    expect(css).toMatch(/\.nf-hand__slot:nth-child\(2\) \{ --turn: 0deg;/u);
    expect(css).toMatch(/\.nf-hand__slot:nth-child\(3\) \{ --turn: 15deg;/u);
    expect(block(".nf-hand__card")).toContain("nf-hand-deal");
    expect(block(".nf-hand__card")).toContain("nf-hand-flip");
    expect(block(".nf-hand__slot")).toContain("nf-hand-fan");
    expect(block(".nf-hand")).toContain("nf-hand-float");
    expect(block(".nf-hand__side--back")).toContain("/brand/jackioh-card-back.svg");
    const reduced = css.slice(css.lastIndexOf("@media (prefers-reduced-motion: reduce)"));
    for (const selector of [".nf-hand", ".nf-hand__slot", ".nf-hand__card"]) expect(reduced, selector).toContain(selector);
    expect(reduced).toContain("animation: none;");
    const used = new Set([...page().html.matchAll(/class="(nf-hand[^"]*)"/gu)].flatMap((match) => (match[1] ?? "").split(" ")));
    expect([...used].sort()).toEqual(["nf-hand", "nf-hand__card", "nf-hand__side", "nf-hand__side--back", "nf-hand__side--face", "nf-hand__slot"]);
    for (const name of used) expect(css, name).toContain(`.${name}`);
  });

  it("#6256 R3127000 the hand's rules are the entry's own: main.tsx imports hand.css, and no other sheet styles the hand", () => {
    // 404.html runs no script when the entry fails to load, so a hand rule in a sheet only a lazy chunk imports
    // never reaches it (notfound.css rides NotFoundPlay.tsx's, #6061).
    expect(readFileSync(join(HERE, "main.tsx"), "utf8")).toMatch(/^import "\.\/notfound\/hand\.css";$/mu);
    const others = cssFiles(HERE)
      .filter((path) => relative(HERE, path).replaceAll("\\", "/") !== "notfound/hand.css")
      .filter((path) => /\.nf-hand/u.test(readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//gu, " ")));
    expect(others.map((path) => relative(HERE, path))).toEqual([]);
  });

  it("R3127000 no public/404.html ships beside the generated one", () => {
    expect(existsSync(join(HERE, "../public/404.html"))).toBe(false);
  });
});

describe("R9232000 the Chinese pages", () => {
  const SHELF = almanacShelf(CATALOG, "cards");
  const TWINNED = PUBLIC_PAGES.filter((page) => hasChineseTwin(page.path));
  const HAN = /\p{Script=Han}/u;
  /** Words that read the same in both languages: the game's name, and the cards Chinese keeps the English name of. */
  const SAME_IN_BOTH = new Set([
    "JackiOh",
    ...Object.values(CHINESE.cards)
      .map((card) => card.name)
      .filter((name) => !HAN.test(name)),
  ]);

  /** The file Cloudflare serves at a Chinese address. */
  const fileOf = (path: string): string =>
    /\/almanac\/[^/]+$/u.test(path) ? `${path.slice(1)}.html` : join(path.slice(1), "index.html");
  const zhHtml = (path: string): string => readFileSync(join(realDir ?? "", fileOf(chinesePathOf(path))), "utf8");
  const enHtml = (path: string): string => readFileSync(join(realDir ?? "", fileOf(path)), "utf8");
  const parse = (html: string): Document => new DOMParser().parseFromString(html, "text/html");

  /** Each `<link rel="alternate">` of a page, as `hreflang href`. */
  const alternatesIn = (html: string): string[] =>
    [...html.matchAll(/<link rel="alternate" hreflang="([^"]*)" href="([^"]*)" \/>/gu)].map((m) => `${m[1] ?? ""} ${m[2] ?? ""}`);

  /** Every sentence a reader of the page meets that holds no Chinese character. */
  function untranslatedIn(doc: Document): string[] {
    const met = [
      doc.title,
      doc.querySelector('meta[name="description"]')?.getAttribute("content") ?? "",
      doc.querySelector('meta[property="og:description"]')?.getAttribute("content") ?? "",
      doc.querySelector('meta[property="og:image:alt"]')?.getAttribute("content") ?? "",
      ...[...doc.querySelectorAll("#root h1, #root h2, #root p, #root a")].map((el) => norm(el.textContent)),
      ...[...doc.querySelectorAll("#root [aria-label]")].map((el) => el.getAttribute("aria-label") ?? ""),
    ];
    return met.filter((text) => text !== "" && !HAN.test(text) && !SAME_IN_BOTH.has(text));
  }

  /** The screens and then the shelf's cards, a few hundred pages to a test, so none nears the per-test limit. */
  const PAGES_PER_TEST = 400;
  const PAIRED = [...PUBLIC_PAGES.filter((page) => hasChineseTwin(page.path)).map((page) => page.path), ...SHELF.map((id) => paths.almanacCard(id))];
  const BATCHES = Array.from({ length: Math.ceil(PAIRED.length / PAGES_PER_TEST) }, (_, at) => [
    at + 1,
    PAIRED.slice(at * PAGES_PER_TEST, (at + 1) * PAGES_PER_TEST),
  ] as const);

  it.each(BATCHES)("R9232000 writes each Chinese page with lang zh-CN, a Chinese title, description and heading, and its own canonical (%i)", (_batch, batch) => {
    expect(TWINNED.map((page) => page.path).sort()).toEqual([...CHINESE_TWINS].sort());
    for (const path of batch) {
      const doc = parse(zhHtml(path));
      const url = `${SITE_ORIGIN}${chinesePathOf(path)}`;
      expect(doc.documentElement.lang, path).toBe("zh-CN");
      expect(doc.querySelectorAll('link[rel="canonical"]'), path).toHaveLength(1);
      expect(attr(doc, 'link[rel="canonical"]', "href"), path).toBe(url);
      expect(attr(doc, 'meta[property="og:url"]', "content"), path).toBe(url);
      expect(doc.querySelectorAll("h1"), path).toHaveLength(1);
      expect(doc.querySelectorAll("title"), path).toHaveLength(1);
      expect(untranslatedIn(doc), path).toEqual([]);
    }
  });

  it("R9232000 gives the home page its Chinese title and hero, no VideoGame or WebSite data, and links to the other Chinese pages", () => {
    const doc = parse(zhHtml(paths.landing));
    expect(doc.title).toBe("JackiOh：浏览器里的 1v1 卡牌对战游戏");
    expect(doc.querySelector("#root .landing-cta--primary")?.getAttribute("href")).toBe("/zh-cn/play");
    expect(jsonLd(doc)).toEqual([]);
    const links = [...doc.querySelectorAll("#root .static-body nav a")].map((a) => a.getAttribute("href"));
    expect(links).toEqual(
      listedPages(PUBLIC_PAGES)
        .filter((page) => page.path !== paths.landing)
        .map((page) => (hasChineseTwin(page.path) ? chinesePathOf(page.path) : page.path)),
    );
    expect(links).toContain(paths.patchNotes);
    expect(links).toContain("/zh-cn/almanac");
    const crumbs = jsonLd(parse(zhHtml(paths.practice)))[0]?.itemListElement;
    expect(crumbs?.map((crumb) => [crumb.name, crumb.item])).toEqual([
      ["首页", `${SITE_ORIGIN}/zh-cn`],
      ["练习模式", `${SITE_ORIGIN}/zh-cn/practice`],
    ]);
  });

  it("R9506000 the Chinese hero has the three doors in Chinese", () => {
    const doors = [...parse(zhHtml(paths.landing)).querySelectorAll("#root a.landing-cta")];
    expect(doors.map((door) => [door.textContent, door.getAttribute("href")])).toEqual([
      ["开始游戏", "/zh-cn/play"],
      ["收藏", "/collection"],
      ["商店", "/shop"],
    ]);
  });

  it("R9232000 every hreflang pair names each other and x-default, and a page with no twin names none", () => {
    const paired = [...TWINNED.map((page) => page.path), ...SHELF.map((id) => paths.almanacCard(id))];
    for (const path of paired) {
      const english = enHtml(path);
      const chinese = zhHtml(path);
      const canonicalOf = (html: string): string => /<link rel="canonical" href="([^"]*)"/u.exec(html)?.[1] ?? "";
      const expected = [`en ${canonicalOf(english)}`, `zh-CN ${canonicalOf(chinese)}`, `x-default ${canonicalOf(english)}`];
      expect(alternatesIn(english), path).toEqual(expected);
      expect(alternatesIn(chinese), path).toEqual(expected);
    }
    const unpaired = PUBLIC_PAGES.filter((page) => !hasChineseTwin(page.path)).map((page) => page.path);
    expect(unpaired).toEqual([paths.login, paths.privacy, paths.terms, paths.copyright, paths.patchNotes, paths.developers]);
    for (const path of unpaired) expect(alternatesIn(enHtml(path)), path).toEqual([]);
    for (const file of [NOT_FOUND_FILE, NOINDEX_FILE]) {
      expect(alternatesIn(readFileSync(join(realDir ?? "", file), "utf8")), file).toEqual([]);
    }
  });

  it("R9232000 an unlisted screen names no alternates", () => {
    const open = ASSAULT_OPEN;
    try {
      setAssaultOpenForTests(false);
      expect(alternatesFor(paths.tower)).toEqual([]);
      setAssaultOpenForTests(true);
      expect(alternatesFor(paths.tower).map((alternate) => alternate.hreflang)).toEqual(["en", "zh-CN", "x-default"]);
    } finally {
      setAssaultOpenForTests(open);
    }
  });

  it("R9232000 writes no Chinese page for a page left out", () => {
    const tree = (dir: string): string[] =>
      readdirSync(dir, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => relative(dir, join(entry.parentPath, entry.name)).replaceAll("\\", "/"));
    const expected = [
      ...CHINESE_TWINS.map((path) => fileOf(chinesePathOf(path))),
      ...SHELF.map((id) => fileOf(chinesePathOf(paths.almanacCard(id)))),
    ].map((file) => file.slice("zh-cn/".length));
    expect(tree(join(realDir ?? "", "zh-cn")).sort()).toEqual(expected.sort());
  });

  it("R9232000 a Chinese card page prints chinese.json's name and texts and links the cards its English text names", () => {
    const cardOf = (id: string) => {
      const def = CATALOG[id];
      if (def === undefined) throw new Error(`the catalog has no ${id}`);
      return def;
    };
    const id = SHELF.find(
      (candidate) =>
        referencesOf(CATALOG, cardOf(candidate)).filter(hasCardPage).length > 0 && cardOf(candidate).radiant.text !== "",
    );
    if (id === undefined) throw new Error("no card names another");
    const def = cardOf(id);
    const entry = CHINESE.cards[id];
    if (entry === undefined) throw new Error(`chinese.json has no ${id}`);
    const worded = { ...def, base: { ...def.base, text: entry.base }, radiant: { ...def.radiant, text: entry.radiant } };
    const doc = parse(zhHtml(paths.almanacCard(id)));
    expect(doc.title).toBe(inLanguage("zh-CN", CHINESE.dictionary, () => cardTitle(entry.name)));
    expect(doc.querySelector("h1")?.textContent).toBe(entry.name);
    const text = norm(doc.querySelector("#root .static-body")?.textContent);
    expect(text).toContain(norm(fillParams(worded, "base")));
    expect(text).toContain(norm(`光辉：${fillParams(worded, "radiant")}`));
    expect(text).toContain(CHINESE.terms.types[def.type]);
    expect(text).toContain(CHINESE.terms.rarities[def.rarity]);
    const named = referencesOf(CATALOG, def).filter(hasCardPage);
    const links = [...doc.querySelectorAll("#root .static-body p a")].map((a) => [a.getAttribute("href"), a.textContent]);
    expect(links).toEqual([
      ...named.map((card) => [`/zh-cn/almanac/${card.id}`, CHINESE.cards[card.id]?.name]),
      ["/zh-cn/almanac", "卡牌图鉴"],
    ]);
  });

  it("R9232000 lists each card of /zh-cn/almanac with its Chinese name and link", () => {
    const doc = parse(zhHtml(paths.almanac));
    const articles = [...doc.querySelectorAll("article")];
    expect(articles.map((article) => article.id)).toEqual(SHELF);
    for (const article of articles) {
      expect(article.querySelector("h2 a")?.getAttribute("href"), article.id).toBe(chinesePathOf(paths.almanacCard(article.id)));
      expect(article.querySelector("h2")?.textContent, article.id).toBe(CHINESE.cards[article.id]?.name);
      expect(article.textContent, article.id).not.toContain("{");
    }
  });

  it("R9232000 the sitemap lists every Chinese page with its English page's date", () => {
    const sitemap = readFileSync(join(realDir ?? "", "sitemap.xml"), "utf8");
    const entries = new Map(
      [...sitemap.matchAll(/<url><loc>([^<]*)<\/loc>(?:<lastmod>([^<]*)<\/lastmod>)?<\/url>/gu)].map((match) => [match[1], match[2]]),
    );
    const paired = [
      ...TWINNED.filter((page) => page.listed !== false).map((page) => page.path),
      ...SHELF.map((id) => paths.almanacCard(id)),
    ];
    for (const path of paired) {
      const chinese = `${SITE_ORIGIN}${chinesePathOf(path)}`;
      expect(entries.has(chinese), path).toBe(true);
      expect(entries.get(chinese), path).toBe(entries.get(`${SITE_ORIGIN}${path}`));
    }
    expect([...entries.keys()].filter((url) => url?.includes("/zh-cn")).sort()).toEqual(
      paired.map((path) => `${SITE_ORIGIN}${chinesePathOf(path)}`).sort(),
    );
  });

  it("R9232000 fails the build rather than write English under /zh-cn", () => {
    const write = (chinese: ChineseSource): void => {
      writeStaticPages({ template: TEMPLATE, pages: PUBLIC_PAGES, cards: CATALOG, patches: [], outDir: publicFiles(), origin: SITE_ORIGIN, chinese });
    };
    const { "Play against the AI": _hero, ...dictionary } = CHINESE.dictionary;
    expect(() => {
      write({ ...CHINESE, dictionary });
    }).toThrow(/zh-CN\.json has no entry for "Play against the AI"/u);
    const { "core-001": _card, ...cards } = CHINESE.cards;
    expect(() => {
      write({ ...CHINESE, cards });
    }).toThrow(/chinese\.json has no entry for core-001/u);
  });
});
