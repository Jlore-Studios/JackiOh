// R10434000: a public page whose engine does not load keeps the title and the text its static page was served with, as
// Google's renderer, which cuts the module short, meets it. Each page is written by the build's own `writeStaticPages`
// and put in the document as the browser parses it, then the client starts over it as `main.tsx` does.

import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { CATALOG } from "@jackioh/cards";
import type { CardDefs } from "@jackioh/shared";
import { afterAll, afterEach, beforeAll, beforeEach, expect, it, vi } from "vitest";

import { landingTestid, shellTestid } from "../auth/testids.ts";
import { at, jsonResponse } from "../test/stubServer.ts";

const NOTICE = "The game didn't load. Check your connection, then try again.";
const CARD = "core-001";
/** The first import of the client's graph and a lazy screen's chunk. */
const SLOW = { timeout: 15_000 };

/** What each `loadWasm()` does; `held` waits until the test fails it. */
let settle: (() => void)[] = [];
let downloads = 0;

vi.doMock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  wasmLoaded: (): boolean => false,
  loadWasm: (): Promise<void> => {
    downloads += 1;
    return new Promise((_done, fail) => {
      settle.push(() => {
        // What Chrome says of a module cut at 32 MiB.
        fail(new Error('WebAssembly.compileStreaming(): section (code 10, "Code") extends past end of the module'));
      });
    });
  },
}));

const { App } = await import("../main.tsx");
const { dropStaticPage, keepStaticPage, staticPageAt } = await import("../net/staticPage.ts");
const { ADDRESSED_PUBLIC_FILES, HEADERS_FILE, PUBLIC_PAGES, readChinese, writeStaticPages } = await import("../../static-pages.ts");

const WEB = join(dirname(fileURLToPath(import.meta.url)), "../..");
let outDir = "";

beforeAll(() => {
  outDir = mkdtempSync(join(tmpdir(), "jackioh-kept-page-"));
  // The public files the build rewrites, which Vite has copied beside the pages by then.
  for (const file of new Set([...ADDRESSED_PUBLIC_FILES, HEADERS_FILE])) {
    mkdirSync(dirname(join(outDir, file)), { recursive: true });
    copyFileSync(join(WEB, "public", file), join(outDir, file));
  }
  const cards: CardDefs = Object.fromEntries(
    Object.entries(CATALOG).filter(([id]) => ["core-001", "core-002", "core-003"].includes(id)),
  );
  writeStaticPages({
    template: readFileSync(join(WEB, "index.html"), "utf8"),
    pages: PUBLIC_PAGES,
    cards,
    patches: [],
    outDir,
    origin: "https://jackioh.example",
    chinese: readChinese(WEB),
  });
});

afterAll(() => {
  rmSync(outDir, { recursive: true, force: true });
});

let host: HTMLElement;

beforeEach(() => {
  settle = [];
  downloads = 0;
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  vi.stubGlobal(
    "fetch",
    vi.fn(() => Promise.resolve(jsonResponse(401, { error: { code: "unauthenticated", message: "signed out" } }))),
  );
});

afterEach(() => {
  cleanup();
  dropStaticPage();
  document.head.replaceChildren();
  document.body.replaceChildren();
  document.documentElement.removeAttribute("lang");
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  at("/");
});

/** The browser parses `file`, served at `address`, and the client starts over it. Returns the page as it was served. */
function open(address: string, file = `${address}/index.html`): Document {
  const served = new DOMParser().parseFromString(readFileSync(join(outDir, file), "utf8"), "text/html");
  at(address);
  document.documentElement.lang = served.documentElement.lang;
  document.head.replaceChildren(...[...served.head.children].map((node) => document.importNode(node, true)));
  document.body.replaceChildren(document.importNode(served.getElementById("root") as HTMLElement, true));
  host = document.getElementById("root") as HTMLElement;
  keepStaticPage(host);
  // `createRoot` empties its container; Testing Library's own root does the same to this one.
  host.replaceChildren();
  render(<App />, { container: host });
  return served;
}

async function fail(): Promise<void> {
  await waitFor(() => {
    expect(settle.length).toBeGreaterThan(0);
  }, SLOW);
  await act(async () => {
    for (const cut of settle.splice(0)) cut();
    await Promise.resolve();
  });
}

const words = (text: string | null | undefined): string => (text ?? "").replace(/\s+/gu, " ").trim();

it.each([
  ["/practice", undefined, "Practice · JackiOh", "pick a difficulty"],
  ["/tutorial", undefined, "Tutorial · JackiOh", "Learn JackiOh in short lessons"],
  ["/almanac", undefined, "Almanac · JackiOh", "Your Units in Defense Position have +2 Attack"],
  [`/almanac/${CARD}`, `almanac/${CARD}.html`, "Big D-fender · JackiOh card", "Your Units in Defense Position have +2 Attack"],
  ["/patch-notes", undefined, "Patch notes · JackiOh", "Every JackiOh patch, newest first"],
  ["/stats", undefined, "Statistics · JackiOh", "win rate"],
])("R10434000 %s keeps its own title and text when the engine does not load", async (address, file, title, phrase) => {
  const served = open(address, file);
  expect(served.title).toBe(title);
  await fail();

  const page = await screen.findByTestId(shellTestid.engineFailed, undefined, SLOW);
  expect(document.title).toBe(title);
  expect(new URL(document.querySelector<HTMLLinkElement>('link[rel="canonical"]')?.href ?? "").pathname).toBe(address);
  expect(words(page.textContent)).toContain(phrase);
  // Every element the page was served with is there, once, beside the notice, and under nothing that hides it.
  const text = served.querySelector("#root > .static-body") as HTMLElement;
  for (const node of text.children) expect(words(page.textContent)).toContain(words(node.textContent));
  expect(page.querySelectorAll("h1")).toHaveLength(1);
  expect(page.querySelector(".static-body")).toBeNull();
  expect(screen.getByRole("alert").textContent).toBe(NOTICE);
  // The page says what it is before it says what went wrong.
  const heading = page.querySelector("h1") as HTMLElement;
  expect(heading.compareDocumentPosition(screen.getByRole("alert")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

it("R10434000 a Chinese twin keeps its Chinese text, marked as Chinese", async () => {
  open("/zh-cn/practice");
  await fail();
  const page = await screen.findByTestId(shellTestid.engineFailed, undefined, SLOW);
  expect(page.querySelector("h1")?.closest("[lang]")?.getAttribute("lang")).toBe("zh-CN");
  expect(page.querySelector("h1")?.textContent).toMatch(/\p{Script=Han}/u);
});

it("R10434000 a card's page is titled with the card while the engine loads, and shows no static text yet", async () => {
  open(`/almanac/${CARD}`, `almanac/${CARD}.html`);
  expect(await screen.findByTestId(shellTestid.engineLoading, undefined, SLOW)).toBeTruthy();
  expect(document.title).toBe("Big D-fender · JackiOh card");
  expect(document.body.textContent).not.toContain("Your Units in Defense Position");
});

it("R10434000 Try again asks for the engine again, and a second failure draws the text again", async () => {
  open("/practice");
  await fail();
  const before = downloads;
  fireEvent.click(await screen.findByTestId(shellTestid.retry, undefined, SLOW));
  expect(await screen.findByTestId(shellTestid.engineLoading, undefined, SLOW)).toBeTruthy();
  expect(downloads).toBeGreaterThan(before);
  await fail();
  expect((await screen.findByTestId(shellTestid.engineFailed, undefined, SLOW)).textContent).toContain("A game against the AI");
});

it("R10434000 R9367000 / keeps its title and its ways in, and draws none of its About text", async () => {
  const served = open("/", "index.html");
  const about = words(served.querySelector(".static-body section p")?.textContent);
  expect(about.length).toBeGreaterThan(20);
  expect(staticPageAt("/")).toBeNull();
  expect(await screen.findByTestId(landingTestid.root, undefined, SLOW)).toBeTruthy();
  await fail();
  expect(await screen.findByTestId(shellTestid.engineNotice, undefined, SLOW)).toBeTruthy();
  expect(document.title).toBe("JackiOh: 1v1 card game in your browser");
  expect(screen.getByTestId(landingTestid.play)).toBeTruthy();
  expect(words(document.body.textContent)).not.toContain(about);
});

it("R10434000 a page served for another address is never drawn as this one's", () => {
  // The noindex page names no address of its own; a moved visitor reads another screen than the one served.
  open("/practice");
  expect(staticPageAt("/practice")).not.toBeNull();
  expect(staticPageAt("/almanac")).toBeNull();
  cleanup();
  document.querySelector('link[rel="canonical"]')?.remove();
  const body = document.createElement("div");
  body.innerHTML = '<div class="static-body"><h1>JackiOh</h1></div>';
  keepStaticPage(body);
  expect(staticPageAt("/practice")).toBeNull();
});
